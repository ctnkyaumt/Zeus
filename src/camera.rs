//! Camera capture for video calls, on every platform: Video4Linux through
//! linuxvideo on Linux, AVFoundation through nokhwa on macOS, and Windows Media
//! Foundation directly on Windows.
//!
//! A camera hands over frames in its own format (YU12/I420, YUYV, NV12, MJPEG, RGB or
//! grey) and at its own size. [`Source`] asks for the mode that best fits the
//! call and turns each frame into tightly packed YUV 4:2:0 at a size within
//! the call's budget, which is what the H.264 encoder and the corner preview
//! both read. A camera is opened, read and dropped on one thread: the
//! platforms' capture objects are not all `Send`.

/// A pixel layout this module converts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixel {
    I420,
    Nv12,
    Yuyv,
    Mjpeg,
    Rgb,
    Bgr,
    Gray,
}

/// One way a camera can deliver: a size, a rate and a layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub pixel: Pixel,
}

/// What one read did.
pub enum Read {
    /// A whole frame landed in the buffer, taken from the camera at this instant: when the driver
    /// handed it over, before any conversion, so the time a frame carries does not depend on how
    /// long its conversion took.
    Frame(std::time::Instant),
    /// The camera delivered something that is not a picture; read again.
    Idle,
    /// The camera is gone: unplugged, taken by another program, or refused.
    Ended,
}

/// The cameras this machine has, as `(id, name)`, the id being what
/// [`Source::open`] takes back.
pub fn cameras() -> Vec<(String, String)> {
    let mut cameras = backend::list();
    for (_, name) in &mut cameras {
        if name.trim().is_empty() {
            *name = "Camera".to_owned();
        } else {
            *name = name.trim().to_owned();
        }
    }
    // A camera listed twice under one name is one camera with a second node.
    let mut seen = std::collections::HashSet::new();
    cameras.retain(|(_, name)| seen.insert(name.clone()));
    cameras
}

/// Whether the camera may be used for a placed video call. Refusal is not a
/// hardware failure: the call simply does not start. Only the macOS permission
/// ask calls this. Tests keep the ask linked on the other platforms.
#[cfg(any(test, target_os = "macos"))]
pub(crate) fn camera_allowed() -> bool {
    backend::authorize().is_ok()
}

#[derive(Default)]
struct DecodeScratch {
    i420: I420,
    columns: Vec<usize>,
}

/// One open camera, delivering YUV 4:2:0 frames of [`Source::size`].
pub struct Source {
    camera: backend::Camera,
    /// The size frames are delivered at, both sides even.
    size: (usize, usize),
    scratch: DecodeScratch,
}

impl Source {
    /// Opens the camera `id` (the first one when `None`) in the mode that
    /// best fits `budget` at `fps`.
    pub fn open(id: Option<&str>, budget: (usize, usize), fps: u32) -> Result<Self, String> {
        let id = match id {
            Some(id) => id.to_owned(),
            None => {
                cameras()
                    .into_iter()
                    .next()
                    .ok_or_else(|| "no camera is connected".to_owned())?
                    .0
            }
        };
        let camera = backend::Camera::open(&id, budget, fps)?;
        let mode = camera.mode();
        let size = fit_even((mode.width as usize, mode.height as usize), budget);
        log::info!(
            "[CALL] camera opened {}x{} {:?} at {} fps, delivering {}x{}",
            mode.width,
            mode.height,
            mode.pixel,
            mode.fps,
            size.0,
            size.1
        );
        Ok(Self {
            camera,
            size,
            scratch: DecodeScratch::default(),
        })
    }

    /// The largest size frames are delivered at, both sides even: the camera's own shape within
    /// the budget it was opened with.
    pub fn size(&self) -> (usize, usize) {
        self.size
    }

    /// The rate a call plans for, from what the driver granted: a camera that reports under 5
    /// frames a second, or would not say, is taken to deliver 30 (see `granted_fps`).
    pub fn fps(&self) -> u32 {
        granted_fps(self.camera.mode().fps)
    }

    /// Waits for the next frame and writes it into `out` as YUV 4:2:0 of `size`: the Y plane,
    /// then U, then V. `size` is [`Source::size`] or a smaller size of the same shape, which is how
    /// a call sends a smaller picture when its path carries less.
    pub fn read(&mut self, out: &mut [u8], size: (usize, usize)) -> Read {
        self.read_cropped(out, size, None)
    }

    /// Like [`Self::read`], but center-crops the raw camera frame horizontally
    /// to `crop_aspect` before scaling to `size`.
    pub fn read_cropped(
        &mut self,
        out: &mut [u8],
        size: (usize, usize),
        crop_aspect: Option<f32>,
    ) -> Read {
        let scratch = &mut self.scratch;
        let mut taken = None;
        let converted = self.camera.read(|pixel, data, width, height, stride| {
            taken = Some(std::time::Instant::now());
            if !to_i420_into(pixel, data, width, height, stride, &mut scratch.i420) {
                return false;
            }
            let columns = &mut scratch.columns;
            let i420 = &scratch.i420;
            i420.scale_cropped_into_scratch(size, crop_aspect, out, columns);
            true
        });
        match converted {
            Ok(true) => Read::Frame(taken.unwrap_or_else(std::time::Instant::now)),
            Ok(false) => Read::Idle,
            Err(error) => {
                log::warn!("[CALL] the camera stopped delivering: {error}");
                Read::Ended
            }
        }
    }

    /// Waits for the next frame and lets it go without converting it: the frames a call does not
    /// send cost a dequeue, not a conversion and a scale of the camera's full picture.
    pub fn skip(&mut self) -> Read {
        let mut taken = None;
        match self
            .camera
            .read(|_, _, _, _, _| taken = Some(std::time::Instant::now()))
        {
            Ok(()) => Read::Frame(taken.unwrap_or_else(std::time::Instant::now)),
            Err(error) => {
                log::warn!("[CALL] the camera stopped delivering: {error}");
                Read::Ended
            }
        }
    }

    /// Stops the stream; the device is released when the source is dropped.
    pub fn stop(&mut self) {
        self.camera.stop();
    }
}

/// The rate a call plans for from what the driver reports. Windows cameras through Media
/// Foundation can report 1 fps while delivering 15 or 30; planning for 1 fps sizes every frame
/// for a whole second and makes every fifth one a keyframe, which floods the link until the
/// measured cadence corrects it. Too high a guess only makes frames smaller until then, so a
/// rate below 5 is taken as unknown.
fn granted_fps(reported: u32) -> u32 {
    if reported < 5 { 30 } else { reported }
}

/// The mode a call asks for: the largest size that fits the budget either
/// way round at a usable rate, raw YUV before MJPEG at the same size since it
/// costs no decoding. A camera with only bigger pictures gives its smallest.
pub fn choose_mode(modes: &[Mode], budget: (usize, usize), fps: u32) -> Option<Mode> {
    let (long, short) = (budget.0.max(budget.1), budget.0.min(budget.1));
    let fits = |mode: &Mode| {
        let (width, height) = (mode.width as usize, mode.height as usize);
        width.max(height) <= long && width.min(height) <= short
    };
    let preference = |pixel: Pixel| match pixel {
        Pixel::I420 | Pixel::Nv12 => 3,
        Pixel::Yuyv => 2,
        Pixel::Mjpeg => 1,
        _ => 0,
    };
    let usable: Vec<&Mode> = modes
        .iter()
        .filter(|mode| mode.fps >= fps.min(15) && mode.width >= 2 && mode.height >= 2)
        .collect();
    let fitting: Vec<&Mode> = usable.iter().copied().filter(|mode| fits(mode)).collect();
    let pool = if fitting.is_empty() { usable } else { fitting };
    pool.into_iter()
        .max_by_key(|mode| {
            let pixels = u64::from(mode.width) * u64::from(mode.height);
            let size = if fits(mode) {
                pixels
            } else {
                u64::MAX - pixels
            };
            (size, mode.fps.min(fps), preference(mode.pixel))
        })
        .copied()
}

/// The modes nokhwa can set on macOS: the fastest of each size and layout. It lists each
/// frame-rate range's lowest rate as a mode of its own, but can set only a range's highest, and
/// the fastest mode of a size is always a range's highest.
#[cfg(any(test, target_os = "macos"))]
fn settable_on_macos(modes: Vec<Mode>) -> Vec<Mode> {
    let mut fastest: Vec<Mode> = Vec::with_capacity(modes.len());
    for mode in modes {
        let same = |kept: &&mut Mode| {
            (kept.width, kept.height, kept.pixel) == (mode.width, mode.height, mode.pixel)
        };
        match fastest.iter_mut().find(same) {
            Some(kept) => kept.fps = kept.fps.max(mode.fps),
            None => fastest.push(mode),
        }
    }
    fastest
}

/// Scales `size` to the largest even size with the same shape that fits
/// `bounds` either way round, never upscaling.
pub fn fit_even(size: (usize, usize), bounds: (usize, usize)) -> (usize, usize) {
    let even = |value: f64| (((value.round() as usize) / 2) * 2).max(2);
    if size.0 == 0 || size.1 == 0 {
        return (even(bounds.0 as f64), even(bounds.1 as f64));
    }
    let (long, short) = (bounds.0.max(bounds.1), bounds.0.min(bounds.1));
    let (fit_w, fit_h) = if size.0 >= size.1 {
        (long, short)
    } else {
        (short, long)
    };
    let scale = (fit_w as f64 / size.0 as f64)
        .min(fit_h as f64 / size.1 as f64)
        .min(1.0);
    (even(size.0 as f64 * scale), even(size.1 as f64 * scale))
}

/// The centered crop rectangle `(x, y, width, height)` inside `src` with even
/// origin and even dimensions when `crop_aspect` (`width / height`) is
/// narrower than `src`; returns `(0, 0, src.0, src.1)` when no horizontal
/// crop is needed (including `None`, non-finite, or non-positive values).
pub fn horizontal_crop_rect(
    src: (usize, usize),
    crop_aspect: Option<f32>,
) -> (usize, usize, usize, usize) {
    if src.0 < 2 || src.1 < 2 {
        return (0, 0, src.0, src.1);
    }
    let Some(target) = crop_aspect.filter(|target| target.is_finite() && *target > 0.0) else {
        return (0, 0, src.0, src.1);
    };
    if target >= src.0 as f32 / src.1 as f32 {
        return (0, 0, src.0, src.1);
    }
    let even_w = src.0 & !1;
    let even_h = src.1 & !1;
    let crop_w = ((src.1 as f32 * target).round() as usize & !1).clamp(2, even_w);
    if crop_w >= even_w {
        return (0, 0, src.0, src.1);
    }
    let x = (src.0 - crop_w) / 2 & !1;
    (x, 0, crop_w, even_h)
}

/// A YUV 4:2:0 picture with both sides even.
#[derive(Debug, Default, PartialEq)]
pub struct I420 {
    pub width: usize,
    pub height: usize,
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
}

impl I420 {
    /// Writes the picture at `size` into `out` (Y, U, V), nearest sample.
    pub fn scale_into(&self, size: (usize, usize), out: &mut [u8]) {
        let mut columns = Vec::new();
        self.scale_into_scratch(size, out, &mut columns);
    }

    /// Writes the picture cropped horizontally to `crop_aspect` and scaled to
    /// `size` into `out` (Y, U, V), nearest sample.
    pub fn scale_cropped_into(
        &self,
        size: (usize, usize),
        crop_aspect: Option<f32>,
        out: &mut [u8],
    ) {
        let mut columns = Vec::new();
        self.scale_cropped_into_scratch(size, crop_aspect, out, &mut columns);
    }

    fn scale_into_scratch(&self, size: (usize, usize), out: &mut [u8], columns: &mut Vec<usize>) {
        self.scale_cropped_into_scratch(size, None, out, columns);
    }

    fn scale_cropped_into_scratch(
        &self,
        size: (usize, usize),
        crop_aspect: Option<f32>,
        out: &mut [u8],
        columns: &mut Vec<usize>,
    ) {
        let (width, height) = size;
        let (chroma_w, chroma_h) = (width / 2, height / 2);
        let (y_out, rest) = out.split_at_mut(width * height);
        let (u_out, v_out) = rest.split_at_mut(chroma_w * chroma_h);
        let (crop_x, crop_y, crop_w, crop_h) =
            horizontal_crop_rect((self.width, self.height), crop_aspect);
        sample_crop_with_scratch(
            &self.y,
            self.width,
            (crop_x, crop_y),
            (crop_w, crop_h),
            y_out,
            (width, height),
            columns,
        );
        let chroma_stride = self.width / 2;
        let chroma_origin = (crop_x / 2, crop_y / 2);
        let chroma_crop = (crop_w / 2, crop_h / 2);
        sample_crop_with_scratch(
            &self.u,
            chroma_stride,
            chroma_origin,
            chroma_crop,
            u_out,
            (chroma_w, chroma_h),
            columns,
        );
        sample_crop_with_scratch(
            &self.v,
            chroma_stride,
            chroma_origin,
            chroma_crop,
            v_out,
            (chroma_w, chroma_h),
            columns,
        );
    }
}

fn crop_row(
    from: &[u8],
    from_stride: usize,
    crop_x: usize,
    crop_w: usize,
    row: usize,
) -> Option<&[u8]> {
    let start = row.checked_mul(from_stride)?.checked_add(crop_x)?;
    let end = start.checked_add(crop_w)?;
    from.get(start..end)
}

/// Copies a cropped region of one plane at another size, taking the nearest sample.
///
/// The source column of every output column is worked out once per plane rather than once per
/// pixel: a 1080p camera scaled for a call is a division per pixel otherwise, on the thread that
/// has to keep up with the camera.
fn sample_crop_with_scratch(
    from: &[u8],
    from_stride: usize,
    crop_origin: (usize, usize),
    crop_size: (usize, usize),
    to: &mut [u8],
    to_size: (usize, usize),
    columns: &mut Vec<usize>,
) {
    if to_size.0 == 0 || to_size.1 == 0 {
        return;
    }
    if crop_origin == (0, 0) && crop_size == to_size && from_stride == to_size.0 {
        let length = to.len().min(from.len());
        to[..length].copy_from_slice(&from[..length]);
        return;
    }
    if crop_size == to_size {
        for (row, line) in to.chunks_exact_mut(to_size.0).take(to_size.1).enumerate() {
            match crop_row(from, from_stride, crop_origin.0, crop_size.0, crop_origin.1 + row) {
                Some(source) => line.copy_from_slice(source),
                None => line.fill(128),
            }
        }
        return;
    }
    columns.clear();
    columns.extend((0..to_size.0).map(|column| column * crop_size.0 / to_size.0));
    for (row, line) in to.chunks_exact_mut(to_size.0).take(to_size.1).enumerate() {
        let src_row = crop_origin.1 + row * crop_size.1 / to_size.1;
        match crop_row(from, from_stride, crop_origin.0, crop_size.0, src_row) {
            Some(source) => {
                for (out, &column) in line.iter_mut().zip(columns.iter()) {
                    *out = source.get(column).copied().unwrap_or(128);
                }
            }
            None => line.fill(128),
        }
    }
}

fn min_row_bytes(pixel: Pixel, width: usize) -> usize {
    match pixel {
        Pixel::I420 | Pixel::Nv12 | Pixel::Gray => width,
        Pixel::Yuyv => width.saturating_mul(2),
        Pixel::Rgb | Pixel::Bgr => width.saturating_mul(3),
        Pixel::Mjpeg => 0,
    }
}

#[cfg(any(test, target_os = "windows"))]
fn mf_unpack_u64(packed: u64) -> (u32, u32) {
    ((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32)
}

#[cfg(any(test, target_os = "windows"))]
fn mf_frame_rate_fps(packed: u64) -> u32 {
    let (num, den) = mf_unpack_u64(packed);
    if num == 0 || den == 0 {
        return 0;
    }
    ((f64::from(num) / f64::from(den)).round() as u32).max(1)
}

#[cfg(any(test, target_os = "windows"))]
fn mf_frame_size(packed: u64) -> (u32, u32) {
    mf_unpack_u64(packed)
}

#[cfg(any(test, target_os = "windows"))]
fn mf_stride_bytes(raw_stride: i32, pixel: Pixel, width: usize) -> usize {
    let min_row = min_row_bytes(pixel, width);
    if raw_stride != 0 {
        (raw_stride.unsigned_abs() as usize).max(min_row)
    } else {
        min_row
    }
}

#[cfg(any(test, target_os = "windows"))]
fn effective_stride(
    pixel: Pixel,
    width: usize,
    height: usize,
    stride: usize,
    data_len: usize,
) -> usize {
    let min_row = min_row_bytes(pixel, width);
    if min_row == 0 || stride <= min_row {
        return stride.max(min_row);
    }
    let expected_strided = match pixel {
        Pixel::Nv12 => stride.checked_mul(height).and_then(|y| {
            stride
                .checked_mul(height.div_ceil(2))
                .and_then(|uv| y.checked_add(uv))
        }),
        Pixel::I420 => stride.checked_mul(height).and_then(|y| {
            (stride / 2)
                .checked_mul(height / 2)
                .and_then(|c| c.checked_mul(2))
                .and_then(|uv| y.checked_add(uv))
        }),
        Pixel::Yuyv | Pixel::Rgb | Pixel::Bgr | Pixel::Gray => stride.checked_mul(height),
        Pixel::Mjpeg => return stride,
    };
    let expected_packed = match pixel {
        Pixel::Nv12 => width.checked_mul(height).and_then(|y| {
            (width.div_ceil(2) * 2)
                .checked_mul(height.div_ceil(2))
                .and_then(|uv| y.checked_add(uv))
        }),
        Pixel::I420 => width.checked_mul(height).and_then(|y| {
            (width / 2)
                .checked_mul(height / 2)
                .and_then(|c| c.checked_mul(2))
                .and_then(|uv| y.checked_add(uv))
        }),
        Pixel::Yuyv | Pixel::Rgb | Pixel::Bgr | Pixel::Gray => min_row.checked_mul(height),
        Pixel::Mjpeg => return stride,
    };
    let packed = expected_strided.is_some_and(|strided_len| data_len < strided_len)
        && expected_packed.is_some_and(|packed_len| data_len >= packed_len);
    if packed { min_row } else { stride }
}

#[cfg(any(test, target_os = "windows"))]
fn flip_rows_into<'a>(
    data: &'a [u8],
    stride: usize,
    height: usize,
    scratch: &'a mut Vec<u8>,
) -> &'a [u8] {
    let needed = stride.saturating_mul(height);
    if stride == 0 || height == 0 || data.len() < needed {
        return data;
    }
    scratch.clear();
    scratch.reserve(needed);
    for row in (0..height).rev() {
        let start = row * stride;
        scratch.extend_from_slice(&data[start..start + stride]);
    }
    scratch.as_slice()
}

/// Converts one camera frame to YUV 4:2:0, dropping an odd last row or
/// column. YU12 requires even dimensions. `None` when the data does not hold a whole frame.
pub fn to_i420(pixel: Pixel, data: &[u8], width: usize, height: usize) -> Option<I420> {
    to_i420_with_stride(pixel, data, width, height, 0)
}

/// Converts one camera frame with an explicit row stride in bytes to YUV 4:2:0,
/// dropping an odd last row or column. `None` when the data does not hold a whole frame.
pub fn to_i420_with_stride(
    pixel: Pixel,
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
) -> Option<I420> {
    let mut dst = I420::default();
    to_i420_into(pixel, data, width, height, stride, &mut dst).then_some(dst)
}

fn to_i420_into(
    pixel: Pixel,
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    dst: &mut I420,
) -> bool {
    let row_stride = stride.max(min_row_bytes(pixel, width));
    match pixel {
        Pixel::I420 => planar_to_i420_into(data, width, height, row_stride, dst),
        Pixel::Yuyv => yuyv_to_i420_into(data, width, height, row_stride, dst),
        Pixel::Nv12 => nv12_to_i420_into(data, width, height, row_stride, dst),
        Pixel::Mjpeg => {
            let Ok(picture) = image::load_from_memory_with_format(data, image::ImageFormat::Jpeg)
            else {
                return false;
            };
            let picture = picture.to_rgb8();
            let (width, height) = (picture.width() as usize, picture.height() as usize);
            rgb_to_i420_into(picture.as_raw(), width, height, 0, false, dst)
        }
        Pixel::Rgb => rgb_to_i420_into(data, width, height, row_stride, false, dst),
        Pixel::Bgr => rgb_to_i420_into(data, width, height, row_stride, true, dst),
        Pixel::Gray => gray_to_i420_into(data, width, height, row_stride, dst),
    }
}

fn gray_to_i420_into(
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    dst: &mut I420,
) -> bool {
    let (even_w, even_h) = (width & !1, height & !1);
    let row_stride = stride.max(width);
    let Some(total) = row_stride.checked_mul(height) else {
        return false;
    };
    if even_w == 0 || even_h == 0 || data.len() < total {
        return false;
    }
    dst.width = even_w;
    dst.height = even_h;
    dst.y.clear();
    dst.y.reserve(even_w * even_h);
    for row in 0..even_h {
        let start = row * row_stride;
        dst.y.extend_from_slice(&data[start..start + even_w]);
    }
    let chroma_len = even_w * even_h / 4;
    dst.u.clear();
    dst.u.resize(chroma_len, 128);
    dst.v.clear();
    dst.v.resize(chroma_len, 128);
    true
}

/// V4L2 YU12 stores Y, U, V in one buffer; chroma rows have half the luma stride.
#[cfg(test)]
fn planar_to_i420(data: &[u8], width: usize, height: usize, stride: usize) -> Option<I420> {
    let mut dst = I420::default();
    planar_to_i420_into(data, width, height, stride, &mut dst).then_some(dst)
}

fn planar_to_i420_into(
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    dst: &mut I420,
) -> bool {
    if width < 2
        || height < 2
        || !width.is_multiple_of(2)
        || !height.is_multiple_of(2)
        || stride < width
        || !stride.is_multiple_of(2)
    {
        return false;
    }
    let Some(y_len) = stride.checked_mul(height) else {
        return false;
    };
    let chroma_stride = stride / 2;
    let Some(chroma_len) = chroma_stride.checked_mul(height / 2) else {
        return false;
    };
    let Some(total) = chroma_len
        .checked_mul(2)
        .and_then(|uv| y_len.checked_add(uv))
    else {
        return false;
    };
    let Some(data) = data.get(..total) else {
        return false;
    };
    let copy_plane =
        |offset: usize, row_stride: usize, columns: usize, rows: usize, out: &mut Vec<u8>| {
            out.clear();
            out.reserve(columns * rows);
            for row in 0..rows {
                let start = offset + row * row_stride;
                out.extend_from_slice(&data[start..start + columns]);
            }
        };
    dst.width = width;
    dst.height = height;
    copy_plane(0, stride, width, height, &mut dst.y);
    copy_plane(y_len, chroma_stride, width / 2, height / 2, &mut dst.u);
    copy_plane(
        y_len + chroma_len,
        chroma_stride,
        width / 2,
        height / 2,
        &mut dst.v,
    );
    true
}

fn yuyv_to_i420_into(
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    dst: &mut I420,
) -> bool {
    let (even_w, even_h) = (width & !1, height & !1);
    let row_stride = stride.max(width.saturating_mul(2));
    let Some(total) = row_stride.checked_mul(height) else {
        return false;
    };
    if even_w == 0 || even_h == 0 || data.len() < total {
        return false;
    }
    dst.width = even_w;
    dst.height = even_h;
    dst.y.clear();
    dst.y.reserve(even_w * even_h);
    dst.u.clear();
    dst.u.reserve(even_w * even_h / 4);
    dst.v.clear();
    dst.v.reserve(even_w * even_h / 4);
    for row in 0..even_h {
        let start = row * row_stride;
        let line = &data[start..start + even_w * 2];
        dst.y.extend(line.iter().step_by(2));
        if row.is_multiple_of(2) {
            let next_start = (row + 1) * row_stride;
            let next = &data[next_start..next_start + even_w * 2];
            for (pair, below) in line.as_chunks::<4>().0.iter().zip(next.as_chunks::<4>().0) {
                dst.u
                    .push(((u16::from(pair[1]) + u16::from(below[1])) / 2) as u8);
                dst.v
                    .push(((u16::from(pair[3]) + u16::from(below[3])) / 2) as u8);
            }
        }
    }
    true
}

fn nv12_to_i420_into(
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    dst: &mut I420,
) -> bool {
    let (even_w, even_h) = (width & !1, height & !1);
    if even_w == 0 || even_h == 0 {
        return false;
    }
    let y_stride = stride.max(width);
    let chroma_stride = if stride > width {
        stride
    } else {
        width.div_ceil(2) * 2
    };
    let chroma_rows = height.div_ceil(2);
    let Some(y_len) = y_stride.checked_mul(height) else {
        return false;
    };
    let Some(uv_len) = chroma_stride.checked_mul(chroma_rows) else {
        return false;
    };
    let Some(total) = y_len.checked_add(uv_len) else {
        return false;
    };
    if data.len() < total {
        return false;
    }
    dst.width = even_w;
    dst.height = even_h;
    dst.y.clear();
    dst.y.reserve(even_w * even_h);
    for row in 0..even_h {
        let start = row * y_stride;
        dst.y.extend_from_slice(&data[start..start + even_w]);
    }
    let chroma = &data[y_len..];
    dst.u.clear();
    dst.u.reserve(even_w * even_h / 4);
    dst.v.clear();
    dst.v.reserve(even_w * even_h / 4);
    for row in 0..even_h / 2 {
        let start = row * chroma_stride;
        let line = &chroma[start..start + even_w];
        for pair in line.as_chunks::<2>().0 {
            dst.u.push(pair[0]);
            dst.v.push(pair[1]);
        }
    }
    true
}

/// BT.601 studio range, which is what H.264 decoders assume by default.
fn rgb_to_i420_into(
    data: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    bgr: bool,
    dst: &mut I420,
) -> bool {
    let (even_w, even_h) = (width & !1, height & !1);
    let row_stride = stride.max(width.saturating_mul(3));
    let Some(total) = row_stride.checked_mul(height) else {
        return false;
    };
    if even_w == 0 || even_h == 0 || data.len() < total {
        return false;
    }
    let pixel = |x: usize, y: usize| {
        let at = y * row_stride + x * 3;
        let (r, g, b) = (
            i32::from(data[at]),
            i32::from(data[at + 1]),
            i32::from(data[at + 2]),
        );
        if bgr { (b, g, r) } else { (r, g, b) }
    };
    let luma = |(r, g, b): (i32, i32, i32)| ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
    dst.width = even_w;
    dst.height = even_h;
    dst.y.clear();
    dst.y.reserve(even_w * even_h);
    for row in 0..even_h {
        for column in 0..even_w {
            dst.y.push(luma(pixel(column, row)).clamp(0, 255) as u8);
        }
    }
    dst.u.clear();
    dst.u.reserve(even_w * even_h / 4);
    dst.v.clear();
    dst.v.reserve(even_w * even_h / 4);
    for row in (0..even_h).step_by(2) {
        for column in (0..even_w).step_by(2) {
            let mut sum = (0, 0, 0);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (r, g, b) = pixel(column + dx, row + dy);
                sum = (sum.0 + r, sum.1 + g, sum.2 + b);
            }
            let (r, g, b) = (sum.0 / 4, sum.1 / 4, sum.2 / 4);
            dst.u
                .push((((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128).clamp(0, 255) as u8);
            dst.v
                .push((((112 * r - 94 * g - 18 * b + 128) >> 8) + 128).clamp(0, 255) as u8);
        }
    }
    true
}

/// Video4Linux, read in Rust through linuxvideo.
#[cfg(target_os = "linux")]
mod backend {
    use super::{Mode, Pixel};
    use linuxvideo::format::{FrameIntervals, FrameSizes, PixFormat, PixelFormat};
    use linuxvideo::{BufType, CapabilityFlags, Device, Fract};

    fn pixel(format: PixelFormat) -> Option<Pixel> {
        match &format.as_fourcc() {
            b"YU12" => Some(Pixel::I420),
            b"NV12" => Some(Pixel::Nv12),
            b"YUYV" => Some(Pixel::Yuyv),
            b"MJPG" | b"JPEG" => Some(Pixel::Mjpeg),
            b"RGB3" => Some(Pixel::Rgb),
            b"BGR3" => Some(Pixel::Bgr),
            b"GREY" => Some(Pixel::Gray),
            _ => None,
        }
    }

    fn fourcc(pixel: Pixel) -> PixelFormat {
        PixelFormat::from_fourcc(*match pixel {
            Pixel::I420 => b"YU12",
            Pixel::Nv12 => b"NV12",
            Pixel::Yuyv => b"YUYV",
            Pixel::Mjpeg => b"MJPG",
            Pixel::Rgb => b"RGB3",
            Pixel::Bgr => b"BGR3",
            Pixel::Gray => b"GREY",
        })
    }

    /// Frames a second from a frame interval.
    fn rate(interval: &Fract) -> u32 {
        if interval.numerator() == 0 {
            0
        } else {
            interval.denominator() / interval.numerator()
        }
    }

    /// The video capture nodes, named by their card. A camera's metadata node
    /// does not capture video and is left out.
    pub fn list() -> Vec<(String, String)> {
        let Ok(devices) = linuxvideo::list() else {
            return Vec::new();
        };
        let mut found: Vec<(String, String)> = devices
            .flatten()
            .filter_map(|device| {
                let capabilities = device.capabilities().ok()?;
                if !capabilities
                    .device_capabilities()
                    .contains(CapabilityFlags::VIDEO_CAPTURE)
                {
                    return None;
                }
                let path = device.path().ok()?;
                Some((
                    path.to_string_lossy().into_owned(),
                    capabilities.card().to_owned(),
                ))
            })
            .collect();
        found.sort();
        found
    }

    /// Every mode the device lists in a layout this module reads.
    fn modes(device: &Device, budget: (usize, usize)) -> Vec<Mode> {
        let mut modes = Vec::new();
        for description in device.formats(BufType::VIDEO_CAPTURE).flatten() {
            let format = description.pixel_format();
            let Some(pixel) = pixel(format) else {
                continue;
            };
            let sizes: Vec<(u32, u32)> = match device.frame_sizes(format) {
                Ok(FrameSizes::Discrete(sizes)) => sizes
                    .iter()
                    .map(|size| (size.width(), size.height()))
                    .collect(),
                // A camera that takes any size within a range is asked for
                // the budget, inside its range.
                Ok(range) => vec![(
                    (budget.0 as u32).clamp(range.min_width(), range.max_width()),
                    (budget.1 as u32).clamp(range.min_height(), range.max_height()),
                )],
                Err(_) => continue,
            };
            for (width, height) in sizes {
                let fps = match device.frame_intervals(format, width, height) {
                    Ok(FrameIntervals::Discrete(intervals)) => intervals
                        .iter()
                        .map(|interval| rate(interval.fract()))
                        .max()
                        .unwrap_or(0),
                    Ok(FrameIntervals::Stepwise(range) | FrameIntervals::Continuous(range)) => {
                        rate(range.min())
                    }
                    // A driver that will not say is taken at its word later.
                    Err(_) => 30,
                };
                modes.push(Mode {
                    width,
                    height,
                    fps,
                    pixel,
                });
            }
        }
        modes
    }

    pub(crate) fn authorize() -> Result<(), String> {
        Ok(())
    }

    pub struct Camera {
        stream: linuxvideo::stream::ReadStream,
        stride: usize,
        mode: Mode,
    }

    impl Camera {
        pub fn open(id: &str, budget: (usize, usize), fps: u32) -> Result<Self, String> {
            authorize()?;
            let device = Device::open(id)
                .map_err(|error| format!("the camera could not be opened: {error}"))?;
            let chosen = super::choose_mode(&modes(&device, budget), budget, fps)
                .ok_or_else(|| "the camera offers no picture format Zeus reads".to_owned())?;
            let capture = device
                .video_capture(PixFormat::new(
                    chosen.width,
                    chosen.height,
                    fourcc(chosen.pixel),
                ))
                .map_err(|error| format!("the camera refused the format: {error}"))?;
            // The driver may have adjusted what was asked for.
            let granted = capture.format();
            let stride = granted.bytes_per_line() as usize;
            let mode = Mode {
                width: granted.width(),
                height: granted.height(),
                fps: chosen.fps,
                pixel: pixel(granted.pixel_format())
                    .ok_or_else(|| "the camera chose a format Zeus does not read".to_owned())?,
            };
            let fps = match capture.set_frame_interval(Fract::new(1, fps.max(1))) {
                Ok(interval) => rate(&interval),
                Err(_) => mode.fps,
            };
            let stream = capture
                .into_stream()
                .map_err(|error| format!("the camera could not start: {error}"))?;
            Ok(Self {
                stream,
                stride,
                mode: Mode { fps, ..mode },
            })
        }

        pub fn mode(&self) -> Mode {
            self.mode
        }

        /// Waits for a frame and hands it to `convert`.
        pub fn read<R>(
            &mut self,
            convert: impl FnOnce(Pixel, &[u8], usize, usize, usize) -> R,
        ) -> Result<R, String> {
            let mode = self.mode;
            let mut convert = Some(convert);
            loop {
                let result = self
                    .stream
                    .dequeue(|view| {
                        if view.is_error() {
                            return Ok(None);
                        }
                        let convert = convert.take().expect("converted once");
                        Ok(Some(convert(
                            mode.pixel,
                            &view,
                            mode.width as usize,
                            mode.height as usize,
                            self.stride,
                        )))
                    })
                    .map_err(|error| error.to_string())?;
                if let Some(result) = result {
                    return Ok(result);
                }
            }
        }

        /// Linux stops the stream when the source is dropped.
        pub fn stop(&mut self) {}
    }
    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn yu12_is_a_readable_capture_format() {
            let format = PixelFormat::from_fourcc(*b"YU12");
            assert_eq!(pixel(format), Some(Pixel::I420));
            assert_eq!(fourcc(Pixel::I420), format);
        }
    }
}

/// AVFoundation on macOS, through nokhwa.
#[cfg(target_os = "macos")]
mod backend {
    use super::{Mode, Pixel};
    use nokhwa::utils::{
        ApiBackend, CameraFormat, CameraIndex, FrameFormat, RequestedFormat, RequestedFormatType,
        Resolution,
    };

    /// The layouts this module reads, as nokhwa names them.
    static READABLE: [FrameFormat; 6] = [
        FrameFormat::NV12,
        FrameFormat::YUYV,
        FrameFormat::MJPEG,
        FrameFormat::RAWRGB,
        FrameFormat::RAWBGR,
        FrameFormat::GRAY,
    ];

    /// How long a person is given to answer macOS's camera permission prompt.
    const PERMISSION_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

    fn pixel(format: FrameFormat) -> Pixel {
        match format {
            FrameFormat::NV12 => Pixel::Nv12,
            FrameFormat::YUYV => Pixel::Yuyv,
            FrameFormat::MJPEG => Pixel::Mjpeg,
            FrameFormat::RAWRGB => Pixel::Rgb,
            FrameFormat::RAWBGR => Pixel::Bgr,
            FrameFormat::GRAY => Pixel::Gray,
        }
    }

    fn frame_format(pixel: Pixel) -> &'static FrameFormat {
        let at = match pixel {
            Pixel::I420 => unreachable!("YU12 is only enumerated by the Linux backend"),
            Pixel::Nv12 => 0,
            Pixel::Yuyv => 1,
            Pixel::Mjpeg => 2,
            Pixel::Rgb => 3,
            Pixel::Bgr => 4,
            Pixel::Gray => 5,
        };
        &READABLE[at]
    }

    pub fn list() -> Vec<(String, String)> {
        match nokhwa::query(ApiBackend::Auto) {
            Ok(found) => found
                .into_iter()
                .map(|info| (info.index().to_string(), info.human_name()))
                .collect(),
            Err(error) => {
                log::warn!("[CALL] the cameras could not be listed: {error}");
                Vec::new()
            }
        }
    }

    /// Asks macOS for the camera, once, and waits for the answer.
    pub(crate) fn authorize() -> Result<(), String> {
        if nokhwa::nokhwa_check() {
            return Ok(());
        }
        let (answer, answered) = std::sync::mpsc::channel();
        let answer = std::sync::Mutex::new(answer);
        nokhwa::nokhwa_initialize(move |granted| {
            if let Ok(answer) = answer.lock() {
                let _ = answer.send(granted);
            }
        });
        match answered.recv_timeout(PERMISSION_WAIT) {
            Ok(true) => Ok(()),
            Ok(false) => Err("macOS did not allow Zeus to use the camera".to_owned()),
            Err(_) => Err("macOS did not answer whether the camera may be used".to_owned()),
        }
    }

    /// nokhwa's AVFoundation backend locks the device for configuration when it sets a
    /// camera's format, but its `unlock` never matches that lock: its `lock` takes `&self`
    /// and so cannot set the flag `unlock` checks. The device stays locked after the call
    /// ends, and other apps that need to configure the camera, such as WhatsApp's WebRTC,
    /// get a blank picture until Zeus exits. Release the lock ourselves once nokhwa has
    /// finished setting the format. One unlock is enough however many times nokhwa locked
    /// it. Drop this when nokhwa fixes its `lock`/`unlock` pair upstream.
    fn release_configuration_lock(unique_id: &str) {
        use objc2_av_foundation::AVCaptureDevice;
        use objc2_foundation::NSString;

        let id = NSString::from_str(unique_id);
        let Some(device) = (unsafe { AVCaptureDevice::deviceWithUniqueID(&id) }) else {
            log::debug!("[CALL] could not find the camera to unlock");
            return;
        };
        unsafe { device.unlockForConfiguration() };
        log::debug!("[CALL] released the camera's configuration lock");
    }

    /// The platform's own device id for the id [`super::cameras`] listed, which is what
    /// nokhwa's backend uses to look the device up.
    fn unique_id(id: &str) -> Option<String> {
        nokhwa::query(ApiBackend::Auto)
            .ok()?
            .into_iter()
            .find(|info| info.index().to_string() == id)
            .map(|info| info.misc())
    }

    /// Releases a camera nokhwa locked on every way out of `Camera::open`, including
    /// when opening or starting the stream fails.
    struct UnlockOnDrop(Option<String>);

    impl Drop for UnlockOnDrop {
        fn drop(&mut self) {
            if let Some(unique_id) = self.0.take() {
                release_configuration_lock(&unique_id);
            }
        }
    }

    /// The mode a camera is first opened in, before its modes can be read.
    ///
    /// On macOS nokhwa lists each of a format's frame-rate ranges as two modes, its lowest
    /// rate and its highest, but can set only a range's highest. The first mode it lists is a
    /// lowest rate, so asking for any mode fails on a camera whose range starts above one frame
    /// a second ("Could not set device property CameraFormat with value 640x480@15FPS"). The
    /// fastest mode is always some range's highest rate, which it can set.
    fn first_request() -> RequestedFormatType {
        RequestedFormatType::AbsoluteHighestFrameRate
    }

    pub struct Camera {
        camera: nokhwa::Camera,
        mode: Mode,
    }

    impl Camera {
        pub fn open(id: &str, budget: (usize, usize), fps: u32) -> Result<Self, String> {
            authorize()?;
            // nokhwa locks the device while setting its format and never unlocks it: release
            // the lock on every way out so another app can configure the camera after us.
            let _unlock = UnlockOnDrop(unique_id(id));
            // The id is what `list` wrote: a number for an index, else the
            // platform's own identifier.
            let index = match id.parse::<u32>() {
                Ok(number) => CameraIndex::Index(number),
                Err(_) => CameraIndex::String(id.to_owned()),
            };
            let any = RequestedFormat::with_formats(first_request(), &READABLE);
            let mut camera = nokhwa::Camera::new(index, any)
                .map_err(|error| format!("the camera could not be opened: {error}"))?;
            let modes: Vec<Mode> = camera
                .compatible_camera_formats()
                .map_err(|error| format!("the camera's formats could not be read: {error}"))?
                .into_iter()
                .map(|format| Mode {
                    width: format.resolution().width(),
                    height: format.resolution().height(),
                    fps: format.frame_rate(),
                    pixel: pixel(format.format()),
                })
                .collect();
            let modes = super::settable_on_macos(modes);
            if let Some(chosen) = super::choose_mode(&modes, budget, fps) {
                let format = CameraFormat::new(
                    Resolution::new(chosen.width, chosen.height),
                    *frame_format(chosen.pixel),
                    chosen.fps,
                );
                let exact = RequestedFormat::with_formats(
                    RequestedFormatType::Exact(format),
                    std::slice::from_ref(frame_format(chosen.pixel)),
                );
                if let Err(error) = camera.set_camera_requset(exact) {
                    log::warn!("[CALL] the camera kept its own format: {error}");
                }
            }
            camera
                .open_stream()
                .map_err(|error| format!("the camera could not start: {error}"))?;
            let format = camera.camera_format();
            let mode = Mode {
                width: format.resolution().width(),
                height: format.resolution().height(),
                fps: format.frame_rate(),
                pixel: pixel(format.format()),
            };
            Ok(Self { camera, mode })
        }

        pub fn mode(&self) -> Mode {
            self.mode
        }

        /// Waits for a frame and hands it to `convert`.
        pub fn read<R>(
            &mut self,
            convert: impl FnOnce(Pixel, &[u8], usize, usize, usize) -> R,
        ) -> Result<R, String> {
            let frame = self.camera.frame().map_err(|error| error.to_string())?;
            let resolution = frame.resolution();
            Ok(convert(
                pixel(frame.source_frame_format()),
                frame.buffer(),
                resolution.width() as usize,
                resolution.height() as usize,
                resolution.width() as usize,
            ))
        }

        pub fn stop(&mut self) {
            if let Err(error) = self.camera.stop_stream() {
                log::debug!("[CALL] the camera stream did not stop cleanly: {error}");
            }
        }
    }
}

/// Video capture on Windows directly through Windows Media Foundation.
#[cfg(target_os = "windows")]
mod backend {
    use std::sync::OnceLock;

    use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, S_FALSE, S_OK};
    use windows::Win32::Media::MediaFoundation::{
        IMFActivate, IMFAttributes, IMFMediaBuffer, IMFMediaSource, IMFMediaType, IMFSample,
        IMFSourceReader, MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_E_NO_MORE_TYPES,
        MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
        MF_SOURCE_READER_FIRST_VIDEO_STREAM, MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED,
        MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes,
        MFCreateMediaType, MFCreateSourceReaderFromMediaSource, MFEnumDeviceSources,
        MFMediaType_Video, MFSTARTUP_NOSOCKET, MFStartup, MFVideoFormat_I420, MFVideoFormat_IYUV,
        MFVideoFormat_MJPG, MFVideoFormat_NV12, MFVideoFormat_RGB24, MFVideoFormat_YUY2,
    };
    use windows::Win32::System::Com::{
        COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
    };
    use windows::core::{GUID, PWSTR};

    use super::{Mode, Pixel};

    const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

    struct ComGuard {
        uninit: bool,
    }

    impl ComGuard {
        fn init() -> Result<Self, String> {
            // SAFETY: `pvreserved` is `None` as required; initializing COM on the
            // calling thread for Media Foundation calls.
            let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if hr == S_OK || hr == S_FALSE {
                Ok(Self { uninit: true })
            } else if hr == RPC_E_CHANGED_MODE {
                Ok(Self { uninit: false })
            } else {
                Err(format!("COM initialization failed: {hr}"))
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.uninit {
                // SAFETY: balanced with a `CoInitializeEx` call on this thread that
                // returned `S_OK` or `S_FALSE`.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn ensure_mf() -> Result<(), String> {
        static MF_STARTED: OnceLock<Result<(), String>> = OnceLock::new();
        MF_STARTED
            .get_or_init(|| {
                // SAFETY: called once per process; Media Foundation stays initialized
                // for the process lifetime to avoid shutdown races with capture objects.
                unsafe { MFStartup(MF_VERSION, MFSTARTUP_NOSOCKET) }
                    .map_err(|error| format!("Media Foundation startup failed: {error}"))
            })
            .clone()
    }

    struct CoTaskMemStr(PWSTR);

    impl Drop for CoTaskMemStr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` was allocated by COM (`CoTaskMemAlloc`) and not yet freed.
                unsafe { CoTaskMemFree(Some(self.0.0.cast())) };
            }
        }
    }

    fn read_attr_string(attr: &IMFAttributes, key: &GUID) -> Option<String> {
        let mut raw = PWSTR::null();
        let mut len = 0_u32;
        // SAFETY: `attr` is valid, `key` points to a static `GUID`, and `raw`/`len`
        // are valid out-parameters.
        unsafe { attr.GetAllocatedString(key, &mut raw, &mut len) }.ok()?;
        let _guard = CoTaskMemStr(raw);
        if raw.is_null() {
            return None;
        }
        // SAFETY: `GetAllocatedString` succeeded and guarantees `raw.0` points to
        // at least `len` valid UTF-16 code units followed by a NUL terminator.
        let slice = unsafe { std::slice::from_raw_parts(raw.0, len as usize) };
        Some(String::from_utf16_lossy(slice))
    }

    struct DeviceList {
        ptr: *mut Option<IMFActivate>,
        count: u32,
    }

    impl DeviceList {
        fn enumerate() -> Result<Self, String> {
            let mut attrs: Option<IMFAttributes> = None;
            // SAFETY: `attrs` is a valid out-parameter for `MFCreateAttributes`.
            unsafe { MFCreateAttributes(&mut attrs, 1) }
                .map_err(|error| format!("could not create device attributes: {error}"))?;
            let attrs = attrs.ok_or_else(|| "device attributes pointer was null".to_owned())?;
            // SAFETY: `attrs` is valid and both GUIDs are static constants.
            unsafe {
                attrs.SetGUID(
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
                )
            }
            .map_err(|error| format!("could not configure video device query: {error}"))?;

            let mut ptr: *mut Option<IMFActivate> = std::ptr::null_mut();
            let mut count = 0_u32;
            // SAFETY: `attrs` is valid and `ptr`/`count` are valid out-parameters.
            unsafe { MFEnumDeviceSources(&attrs, &mut ptr, &mut count) }
                .map_err(|error| format!("could not enumerate cameras: {error}"))?;

            Ok(Self { ptr, count })
        }

        fn as_slice(&self) -> &[Option<IMFActivate>] {
            if self.ptr.is_null() || self.count == 0 {
                &[]
            } else {
                // SAFETY: `MFEnumDeviceSources` initialized `self.count` contiguous
                // `Option<IMFActivate>` slots valid until `self` drops.
                unsafe { std::slice::from_raw_parts(self.ptr, self.count as usize) }
            }
        }
    }

    impl Drop for DeviceList {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                for index in 0..self.count as usize {
                    // SAFETY: each slot in `0..self.count` was initialized by
                    // `MFEnumDeviceSources` and is dropped once here.
                    unsafe { std::ptr::drop_in_place(self.ptr.add(index)) };
                }
                // SAFETY: `self.ptr` was allocated by `MFEnumDeviceSources` via COM.
                unsafe { CoTaskMemFree(Some(self.ptr.cast())) };
            }
        }
    }

    pub fn list() -> Vec<(String, String)> {
        let Ok(_com) = ComGuard::init() else {
            log::warn!("[CALL] the cameras could not be listed: COM initialization failed");
            return Vec::new();
        };
        if let Err(error) = ensure_mf() {
            log::warn!("[CALL] the cameras could not be listed: {error}");
            return Vec::new();
        }
        let devices = match DeviceList::enumerate() {
            Ok(devices) => devices,
            Err(error) => {
                log::warn!("[CALL] the cameras could not be listed: {error}");
                return Vec::new();
            }
        };
        devices
            .as_slice()
            .iter()
            .enumerate()
            .filter_map(|(index, slot)| {
                let activate = slot.as_ref()?;
                let id = read_attr_string(
                    activate,
                    &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
                )
                .filter(|id| !id.is_empty())
                .unwrap_or_else(|| index.to_string());
                let name = read_attr_string(activate, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME)
                    .unwrap_or_default();
                Some((id, name))
            })
            .collect()
    }

    pub(crate) fn authorize() -> Result<(), String> {
        Ok(())
    }

    fn find_activate(devices: &DeviceList, id: &str) -> Option<IMFActivate> {
        let slice = devices.as_slice();
        if let Some(activate) = slice.iter().flatten().find(|activate| {
            read_attr_string(
                activate,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK,
            )
            .as_deref()
                == Some(id)
        }) {
            return Some(activate.clone());
        }
        let index = id.parse::<usize>().ok()?;
        slice.get(index)?.clone()
    }

    struct ShutdownOnError(Option<IMFMediaSource>);

    impl Drop for ShutdownOnError {
        fn drop(&mut self) {
            if let Some(source) = self.0.take() {
                // SAFETY: `source` is an active `IMFMediaSource` being released on open failure.
                let _ = unsafe { source.Shutdown() };
            }
        }
    }

    struct BufferLock<'a>(&'a IMFMediaBuffer);

    impl Drop for BufferLock<'_> {
        fn drop(&mut self) {
            // SAFETY: `self.0` was successfully locked by `IMFMediaBuffer::Lock`.
            let _ = unsafe { self.0.Unlock() };
        }
    }

    fn pixel_from_subtype(subtype: GUID) -> Option<Pixel> {
        if subtype == MFVideoFormat_NV12 {
            Some(Pixel::Nv12)
        } else if subtype == MFVideoFormat_I420 || subtype == MFVideoFormat_IYUV {
            Some(Pixel::I420)
        } else if subtype == MFVideoFormat_YUY2 {
            Some(Pixel::Yuyv)
        } else if subtype == MFVideoFormat_MJPG {
            Some(Pixel::Mjpeg)
        } else if subtype == MFVideoFormat_RGB24 {
            Some(Pixel::Bgr)
        } else {
            None
        }
    }

    fn parse_media_type(
        media_type: &IMFMediaType,
        fallback_fps: u32,
    ) -> Option<(Mode, usize, bool)> {
        // SAFETY: `media_type` is valid; attribute keys point to static GUIDs.
        let subtype = unsafe { media_type.GetGUID(&MF_MT_SUBTYPE) }.ok()?;
        let pixel = pixel_from_subtype(subtype)?;
        // SAFETY: `MF_MT_FRAME_SIZE` packs `(width, height)` into a `u64`.
        let packed_size = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE) }.ok()?;
        let (width, height) = super::mf_frame_size(packed_size);
        if width < 2 || height < 2 {
            return None;
        }
        // SAFETY: `MF_MT_FRAME_RATE` packs `(numerator, denominator)` into a `u64`.
        let fps = unsafe { media_type.GetUINT64(&MF_MT_FRAME_RATE) }
            .ok()
            .map(super::mf_frame_rate_fps)
            .filter(|&rate| rate > 0)
            .unwrap_or(fallback_fps);
        // SAFETY: `MF_MT_DEFAULT_STRIDE` stores a two's-complement `i32` in `u32`.
        let raw_stride = unsafe { media_type.GetUINT32(&MF_MT_DEFAULT_STRIDE) }
            .ok()
            .map(|value| i32::from_ne_bytes(value.to_ne_bytes()))
            .unwrap_or(0);
        let stride = super::mf_stride_bytes(raw_stride, pixel, width as usize);
        let bottom_up = raw_stride < 0;
        Some((
            Mode {
                width,
                height,
                fps,
                pixel,
            },
            stride,
            bottom_up,
        ))
    }

    fn native_modes(reader: &IMFSourceReader) -> Vec<(Mode, IMFMediaType)> {
        let mut out = Vec::new();
        for index in 0.. {
            // SAFETY: `reader` is a valid `IMFSourceReader` for `STREAM`.
            let media_type = match unsafe { reader.GetNativeMediaType(STREAM, index) } {
                Ok(media_type) => media_type,
                Err(error) => {
                    if error.code() != MF_E_NO_MORE_TYPES {
                        log::debug!(
                            "[CALL] stopped reading native camera formats at {index}: {error}"
                        );
                    }
                    break;
                }
            };
            if let Some((mode, _, _)) = parse_media_type(&media_type, 30) {
                out.push((mode, media_type));
            }
        }
        out
    }

    fn read_active_media_type(
        reader: &IMFSourceReader,
        fallback_fps: u32,
    ) -> Result<(Mode, usize, bool), String> {
        // SAFETY: `reader` is a valid `IMFSourceReader` for `STREAM`.
        let media_type = unsafe { reader.GetCurrentMediaType(STREAM) }
            .map_err(|error| format!("the camera's active format could not be read: {error}"))?;
        parse_media_type(&media_type, fallback_fps)
            .ok_or_else(|| "the camera chose a picture format Zeus does not read".to_owned())
    }

    fn request_nv12(reader: &IMFSourceReader) -> Result<(), String> {
        // SAFETY: allocates an `IMFMediaType` for NV12 fallback negotiation.
        let nv12 = unsafe { MFCreateMediaType() }
            .map_err(|error| format!("could not create NV12 media type: {error}"))?;
        // SAFETY: `nv12` and `reader` are valid COM interfaces and GUIDs are static.
        unsafe { nv12.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video) }
            .and_then(|()| unsafe { nv12.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12) })
            .and_then(|()| unsafe { reader.SetCurrentMediaType(STREAM, None, &nv12) })
            .map_err(|error| format!("the camera offers no picture format Zeus reads: {error}"))
    }

    pub struct Camera {
        reader: Option<IMFSourceReader>,
        source: Option<IMFMediaSource>,
        mode: Mode,
        stride: usize,
        bottom_up: bool,
        flip_scratch: Vec<u8>,
        _com: ComGuard,
    }

    impl Camera {
        pub fn open(id: &str, budget: (usize, usize), fps: u32) -> Result<Self, String> {
            authorize()?;
            let com = ComGuard::init()?;
            ensure_mf()?;
            let devices = DeviceList::enumerate()?;
            let activate = find_activate(&devices, id)
                .ok_or_else(|| "the camera could not be found".to_owned())?;
            drop(devices);
            // SAFETY: `activate` is a valid video capture `IMFActivate`.
            let source: IMFMediaSource = unsafe { activate.ActivateObject() }
                .map_err(|error| format!("the camera could not be opened: {error}"))?;
            drop(activate);
            let mut source = ShutdownOnError(Some(source));

            let no_attributes: Option<&IMFAttributes> = None;
            let reader = {
                let Some(media_source) = source.0.as_ref() else {
                    return Err("the camera could not be opened".to_owned());
                };
                // SAFETY: `media_source` is active; leaving attributes `None` allows Media
                // Foundation converters to decode or convert exotic camera formats.
                unsafe { MFCreateSourceReaderFromMediaSource(media_source, no_attributes) }
                    .map_err(|error| format!("the camera could not start: {error}"))?
            };

            let native = native_modes(&reader);
            let modes: Vec<Mode> = native.iter().map(|(mode, _)| *mode).collect();
            let mut chosen_fps = 0_u32;
            let selected = super::choose_mode(&modes, budget, fps).or_else(|| {
                native
                    .iter()
                    .max_by_key(|(mode, _)| {
                        (mode.fps, matches!(mode.pixel, Pixel::I420 | Pixel::Nv12))
                    })
                    .map(|(mode, _)| *mode)
            });
            if let Some(chosen) = selected {
                chosen_fps = chosen.fps;
                if let Some((_, media_type)) = native.iter().find(|(mode, _)| *mode == chosen) {
                    // SAFETY: `reader` and `media_type` are valid COM interfaces.
                    let set = unsafe { reader.SetCurrentMediaType(STREAM, None, media_type) };
                    if let Err(error) = set {
                        log::warn!("[CALL] the camera kept its own format: {error}");
                    }
                }
            } else {
                request_nv12(&reader)?;
            }

            let (mode, stride, bottom_up) = match read_active_media_type(&reader, chosen_fps) {
                Ok(active) => active,
                Err(error) => {
                    if native.is_empty() {
                        return Err(error);
                    }
                    request_nv12(&reader)?;
                    read_active_media_type(&reader, chosen_fps)?
                }
            };

            Ok(Self {
                reader: Some(reader),
                source: source.0.take(),
                mode,
                stride,
                bottom_up,
                flip_scratch: Vec::new(),
                _com: com,
            })
        }

        pub fn mode(&self) -> Mode {
            self.mode
        }

        fn refresh_media_type(&mut self) -> Result<(), String> {
            let Some(reader) = self.reader.as_ref() else {
                return Err("camera stopped".to_owned());
            };
            let (mode, stride, bottom_up) = read_active_media_type(reader, self.mode.fps)?;
            self.mode = mode;
            self.stride = stride;
            self.bottom_up = bottom_up;
            Ok(())
        }

        /// Waits for a frame and hands it to `convert`.
        pub fn read<R>(
            &mut self,
            convert: impl FnOnce(Pixel, &[u8], usize, usize, usize) -> R,
        ) -> Result<R, String> {
            const MAX_EMPTY_READS: usize = 32;
            let mut convert = Some(convert);
            for _ in 0..MAX_EMPTY_READS {
                let (flags, sample) = {
                    let Some(reader) = self.reader.as_ref() else {
                        return Err("camera stopped".to_owned());
                    };
                    let mut flags = 0_u32;
                    let mut sample: Option<IMFSample> = None;
                    // SAFETY: `reader` is valid and `flags`/`sample` are valid out-params.
                    unsafe {
                        reader.ReadSample(
                            STREAM,
                            0,
                            None,
                            Some(&mut flags),
                            None,
                            Some(&mut sample),
                        )
                    }
                    .map_err(|error| format!("camera read failed: {error}"))?;
                    (flags, sample)
                };
                if (flags & (MF_SOURCE_READERF_ERROR.0 as u32)) != 0 {
                    return Err("camera stream reported an error".to_owned());
                }
                if (flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 as u32)) != 0 {
                    return Err("camera stream ended".to_owned());
                }
                if (flags & (MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32)) != 0 {
                    self.refresh_media_type()?;
                }
                let Some(sample) = sample else {
                    continue;
                };
                // SAFETY: `sample` is a valid `IMFSample` returned by `ReadSample`.
                let buffer = unsafe { sample.ConvertToContiguousBuffer() }
                    .map_err(|error| format!("could not read camera buffer: {error}"))?;
                let mut data_ptr = std::ptr::null_mut();
                let mut current_len = 0_u32;
                // SAFETY: `buffer` is valid and `data_ptr`/`current_len` are valid out-params.
                unsafe { buffer.Lock(&mut data_ptr, None, Some(&mut current_len)) }
                    .map_err(|error| format!("could not lock camera buffer: {error}"))?;
                let _lock = BufferLock(&buffer);
                if data_ptr.is_null() || current_len == 0 {
                    continue;
                }
                // SAFETY: `IMFMediaBuffer::Lock` guarantees `data_ptr` is valid for
                // `current_len` bytes until `_lock` drops and unlocks `buffer`.
                let slice = unsafe { std::slice::from_raw_parts(data_ptr, current_len as usize) };
                let width = self.mode.width as usize;
                let height = self.mode.height as usize;
                let stride = super::effective_stride(
                    self.mode.pixel,
                    width,
                    height,
                    self.stride,
                    slice.len(),
                );
                let frame = if self.bottom_up
                    && matches!(
                        self.mode.pixel,
                        Pixel::Rgb | Pixel::Bgr | Pixel::Yuyv | Pixel::Gray
                    ) {
                    super::flip_rows_into(slice, stride, height, &mut self.flip_scratch)
                } else {
                    slice
                };
                if let Some(convert) = convert.take() {
                    return Ok(convert(self.mode.pixel, frame, width, height, stride));
                }
            }
            Err("camera produced no video frames".to_owned())
        }

        pub fn stop(&mut self) {
            self.reader.take();
            if let Some(source) = self.source.take() {
                // SAFETY: `reader` has already been released; `source` is shut down
                // once before being dropped and before `_com` uninitializes COM.
                let _ = unsafe { source.Shutdown() };
            }
        }
    }

    impl Drop for Camera {
        fn drop(&mut self) {
            self.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yu12_keeps_luma_and_separate_chroma_planes() {
        let data = [1, 2, 3, 4, 5, 6, 7, 8, 40, 50, 180, 200];
        let picture = to_i420(Pixel::I420, &data, 4, 2).unwrap();
        assert_eq!(picture.y, data[..8]);
        assert_eq!(picture.u, [40, 50]);
        assert_eq!(picture.v, [180, 200]);
        let mut out = [0; 12];
        picture.scale_into((4, 2), &mut out);
        assert_eq!(out, data);
    }

    #[test]
    fn yu12_skips_padding_in_each_plane() {
        let data = [1, 2, 99, 99, 3, 4, 99, 99, 50, 99, 200, 99];
        let picture = planar_to_i420(&data, 2, 2, 4).unwrap();
        assert_eq!(picture.y, [1, 2, 3, 4]);
        assert_eq!(picture.u, [50]);
        assert_eq!(picture.v, [200]);
    }

    #[test]
    fn yu12_preserves_multiple_chroma_rows_with_padding() {
        let mut data = Vec::new();
        for row in 0..4u8 {
            data.extend([row; 4]);
            data.extend([99; 4]);
        }
        for row in [[40, 41], [42, 43], [180, 181], [182, 183]] {
            data.extend(row);
            data.extend([99; 2]);
        }
        let picture = planar_to_i420(&data, 4, 4, 8).unwrap();
        assert_eq!(picture.y, [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3]);
        assert_eq!(picture.u, [40, 41, 42, 43]);
        assert_eq!(picture.v, [180, 181, 182, 183]);
    }

    #[test]
    fn yu12_refuses_short_frames_and_invalid_layouts() {
        for length in 0..12 {
            assert!(planar_to_i420(&[0; 12][..length], 2, 2, 4).is_none());
        }
        for (width, height, stride) in [
            (0, 2, 2),
            (2, 0, 2),
            (3, 2, 4),
            (2, 3, 2),
            (4, 2, 2),
            (2, 2, 3),
            (2, 2, usize::MAX - 1),
        ] {
            assert!(planar_to_i420(&[0; 32], width, height, stride).is_none());
        }
    }

    #[test]
    fn an_iriun_only_mode_is_usable_without_a_format_fallback() {
        let mode = Mode {
            width: 1280,
            height: 720,
            fps: 30,
            pixel: Pixel::I420,
        };
        assert_eq!(choose_mode(&[mode], (1280, 720), 25), Some(mode));
    }

    #[test]
    #[ignore = "opens the real camera; run manually with Iriun connected"]
    fn hardware_yu12_capture_encodes_and_decodes() {
        use openh264::formats::YUVSource as _;
        let mut source = Source::open(None, (1280, 720), 25).expect("camera opens");
        assert_eq!(
            source.camera.mode().pixel,
            Pixel::I420,
            "select a YU12 camera"
        );
        let (width, height) = source.size();
        let mut frame = vec![0; width * height * 3 / 2];
        let mut encoder = openh264::encoder::Encoder::new().unwrap();
        let mut decoder = openh264::decoder::Decoder::new().unwrap();
        for _ in 0..3 {
            assert!(matches!(
                source.read(&mut frame, (width, height)),
                Read::Frame(_)
            ));
            let (y, chroma) = frame.split_at(width * height);
            let (u, v) = chroma.split_at(width * height / 4);
            let picture = openh264::formats::YUVSlices::new(
                (y, u, v),
                (width, height),
                (width, width / 2, width / 2),
            );
            let unit = encoder.encode(&picture).expect("frame encodes").to_vec();
            assert!(!unit.is_empty());
            let decoded = decoder
                .decode(&unit)
                .expect("frame decodes")
                .expect("whole picture");
            assert_eq!(decoded.dimensions(), (width, height));
        }
        source.stop();
        eprintln!(
            "Captured, encoded and decoded 3 YU12 frames at {width}x{height}; no images saved"
        );
    }

    #[test]
    fn yuyv_keeps_every_luma_sample_and_averages_chroma_down() {
        // Two by two: Y0 U Y1 V on each row.
        let data = [10, 100, 20, 200, 30, 110, 40, 210];
        let picture = to_i420(Pixel::Yuyv, &data, 2, 2).unwrap();
        assert_eq!(picture.y, [10, 20, 30, 40]);
        assert_eq!(picture.u, [105]);
        assert_eq!(picture.v, [205]);
    }

    #[test]
    fn nv12_splits_its_interleaved_chroma() {
        let data = [1, 2, 3, 4, 50, 60];
        let picture = to_i420(Pixel::Nv12, &data, 2, 2).unwrap();
        assert_eq!(picture.y, [1, 2, 3, 4]);
        assert_eq!(picture.u, [50]);
        assert_eq!(picture.v, [60]);
    }

    #[test]
    fn white_and_black_land_at_the_ends_of_studio_range() {
        let white = to_i420(Pixel::Rgb, &[255; 12], 2, 2).unwrap();
        assert!(white.y.iter().all(|&y| y == 235), "{:?}", white.y);
        assert_eq!(white.u, [128]);
        let black = to_i420(Pixel::Bgr, &[0; 12], 2, 2).unwrap();
        assert!(black.y.iter().all(|&y| y == 16));
    }

    #[test]
    fn a_jpeg_frame_is_decoded() {
        let mut jpeg = Vec::new();
        image::RgbImage::from_pixel(4, 2, image::Rgb([200, 200, 200]))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        let picture = to_i420(Pixel::Mjpeg, &jpeg, 4, 2).unwrap();
        assert_eq!((picture.width, picture.height), (4, 2));
        assert_eq!(picture.u.len(), 2);
    }

    #[test]
    fn an_odd_or_short_frame_is_cropped_or_refused() {
        let picture = to_i420(Pixel::Gray, &[7; 15], 5, 3).unwrap();
        assert_eq!((picture.width, picture.height), (4, 2));
        assert!(to_i420(Pixel::Yuyv, &[0; 4], 2, 2).is_none());
    }

    #[test]
    fn a_frame_is_scaled_into_the_delivered_size() {
        let picture = I420 {
            width: 4,
            height: 4,
            y: (0..16).collect(),
            u: vec![1, 2, 3, 4],
            v: vec![5, 6, 7, 8],
        };
        let mut out = vec![0; 2 * 2 + 2];
        picture.scale_into((2, 2), &mut out);
        assert_eq!(out, [0, 2, 8, 10, 1, 5]);
    }

    #[test]
    fn horizontal_crop_rect_centers_even_crops_and_skips_wider_or_invalid_aspects() {
        assert_eq!(horizontal_crop_rect((1280, 720), Some(9.0 / 16.0)), (438, 0, 404, 720));
        assert_eq!(horizontal_crop_rect((1280, 720), Some(2.0 / 3.0)), (400, 0, 480, 720));
        assert_eq!(horizontal_crop_rect((1280, 720), Some(3.0 / 4.0)), (370, 0, 540, 720));
        for aspect in [
            Some(16.0 / 9.0),
            Some(2.0),
            None,
            Some(0.0),
            Some(f32::NAN),
            Some(-1.0),
            Some(f32::INFINITY),
        ] {
            assert_eq!(horizontal_crop_rect((1280, 720), aspect), (0, 0, 1280, 720));
        }
        assert_eq!(horizontal_crop_rect((720, 1280), Some(9.0 / 16.0)), (0, 0, 720, 1280));
        assert_eq!(horizontal_crop_rect((720, 1280), Some(0.5)), (40, 0, 640, 1280));
        assert_eq!(horizontal_crop_rect((2, 2), Some(0.1)), (0, 0, 2, 2));
        assert_eq!(horizontal_crop_rect((1, 4), Some(0.5)), (0, 0, 1, 4));
        assert_eq!(horizontal_crop_rect((4, 1), Some(0.5)), (0, 0, 4, 1));
        assert_eq!(horizontal_crop_rect((9, 5), Some(1.0)), (2, 0, 4, 4));
        assert_eq!(horizontal_crop_rect((9, 5), Some(2.0)), (0, 0, 9, 5));
        assert_eq!(horizontal_crop_rect((11, 6), Some(0.5)), (4, 0, 2, 6));
    }

    #[test]
    fn scale_cropped_into_crops_center_with_even_chroma_before_scaling() {
        let mut y = Vec::with_capacity(8 * 4);
        for row in 0..4u8 {
            for col in 0..8u8 {
                y.push(row * 10 + col);
            }
        }
        let picture = I420 {
            width: 8,
            height: 4,
            y,
            u: vec![40, 41, 42, 43, 44, 45, 46, 47],
            v: vec![50, 51, 52, 53, 54, 55, 56, 57],
        };

        let mut unscaled = vec![0; 4 * 4 * 3 / 2];
        picture.scale_cropped_into((4, 4), Some(1.0), &mut unscaled);
        assert_eq!(
            unscaled,
            [
                2, 3, 4, 5, 12, 13, 14, 15, 22, 23, 24, 25, 32, 33, 34, 35, // Y
                41, 42, 45, 46, // U
                51, 52, 55, 56, // V
            ]
        );

        let mut scaled = vec![0; 2 * 2 * 3 / 2];
        picture.scale_cropped_into((2, 2), Some(1.0), &mut scaled);
        assert_eq!(scaled, [2, 4, 22, 24, 41, 51]);

        let mut uncropped = vec![0; 4 * 2 * 3 / 2];
        let mut expected = vec![0; 4 * 2 * 3 / 2];
        picture.scale_cropped_into((4, 2), None, &mut uncropped);
        picture.scale_into((4, 2), &mut expected);
        assert_eq!(uncropped, expected);
    }

    #[test]
    fn the_size_fits_the_budget_either_way_round_without_upscaling() {
        assert_eq!(fit_even((1920, 1080), (1280, 720)), (1280, 720));
        assert_eq!(fit_even((1080, 1920), (1280, 720)), (720, 1280));
        assert_eq!(fit_even((640, 480), (1280, 720)), (640, 480));
        assert_eq!(fit_even((641, 481), (1280, 720)), (640, 480));
    }

    #[test]
    fn an_implausibly_low_reported_rate_is_planned_as_thirty() {
        assert_eq!(granted_fps(0), 30);
        assert_eq!(granted_fps(1), 30);
        assert_eq!(granted_fps(4), 30);
        assert_eq!(granted_fps(5), 5);
        assert_eq!(granted_fps(15), 15);
    }

    #[test]
    fn a_call_asks_for_the_largest_mode_that_fits_at_a_usable_rate() {
        let mode = |width, height, pixel, fps| Mode {
            width,
            height,
            fps,
            pixel,
        };
        let modes = [
            mode(1920, 1080, Pixel::Mjpeg, 30),
            mode(1280, 720, Pixel::Mjpeg, 30),
            mode(1280, 720, Pixel::Yuyv, 10),
            mode(640, 480, Pixel::Yuyv, 30),
        ];
        let chosen = choose_mode(&modes, (1280, 720), 20).unwrap();
        assert_eq!((chosen.width, chosen.height), (1280, 720));
        assert_eq!(chosen.pixel, Pixel::Mjpeg, "YUYV at 10 fps is too slow");
        // Raw YUV wins a tie.
        let tie = [
            mode(640, 480, Pixel::Mjpeg, 30),
            mode(640, 480, Pixel::Yuyv, 30),
        ];
        assert_eq!(
            choose_mode(&tie, (1280, 720), 20).unwrap().pixel,
            Pixel::Yuyv
        );
        // A camera with only bigger pictures gives its smallest.
        let big = [
            mode(3840, 2160, Pixel::Mjpeg, 30),
            mode(1920, 1080, Pixel::Mjpeg, 30),
        ];
        assert_eq!(choose_mode(&big, (1280, 720), 20).unwrap().width, 1920);
        // A portrait camera fits the budget turned upright.
        let upright = [mode(720, 1280, Pixel::Nv12, 30)];
        assert_eq!(choose_mode(&upright, (1280, 720), 20).unwrap().height, 1280);
    }

    #[test]
    fn macos_keeps_only_the_fastest_rate_of_each_mode() {
        let mode = |width, height, pixel, fps| Mode {
            width,
            height,
            fps,
            pixel,
        };
        // A 15 to 30 fps range is listed as 15 and 30; only 30 can be set.
        let listed = vec![
            mode(640, 480, Pixel::Yuyv, 15),
            mode(640, 480, Pixel::Yuyv, 30),
            mode(1280, 720, Pixel::Yuyv, 15),
            mode(1280, 720, Pixel::Yuyv, 30),
            mode(1280, 720, Pixel::Mjpeg, 24),
        ];
        assert_eq!(
            settable_on_macos(listed),
            vec![
                mode(640, 480, Pixel::Yuyv, 30),
                mode(1280, 720, Pixel::Yuyv, 30),
                mode(1280, 720, Pixel::Mjpeg, 24),
            ]
        );
    }

    #[test]
    fn mf_frame_rate_decodes_integer_and_fractional_rates() {
        let pack = |num: u32, den: u32| (u64::from(num) << 32) | u64::from(den);
        assert_eq!(mf_frame_rate_fps(pack(30, 1)), 30);
        assert_eq!(mf_frame_rate_fps(pack(30000, 1001)), 30);
        assert_eq!(mf_frame_rate_fps(pack(15000, 1001)), 15);
        assert_eq!(mf_frame_rate_fps(pack(60, 1)), 60);
        assert_eq!(mf_frame_rate_fps(pack(2997, 100)), 30);
        assert_eq!(mf_frame_rate_fps(pack(0, 1)), 0);
        assert_eq!(mf_frame_rate_fps(pack(30, 0)), 0);
    }

    #[test]
    fn mf_frame_size_unpacks_width_and_height() {
        assert_eq!(mf_frame_size((1280_u64 << 32) | 720), (1280, 720));
        assert_eq!(mf_frame_size((1920_u64 << 32) | 1080), (1920, 1080));
    }

    #[test]
    fn choose_mode_prefers_720p_nv12_from_fractional_rate_over_1080p_mjpeg() {
        let fractional_30 = mf_frame_rate_fps((30000_u64 << 32) | 1001);
        assert_eq!(fractional_30, 30);
        let modes = [
            Mode {
                width: 1920,
                height: 1080,
                fps: fractional_30,
                pixel: Pixel::Mjpeg,
            },
            Mode {
                width: 1280,
                height: 720,
                fps: fractional_30,
                pixel: Pixel::Nv12,
            },
            Mode {
                width: 1280,
                height: 720,
                fps: mf_frame_rate_fps((30_u64 << 32) | 1),
                pixel: Pixel::Mjpeg,
            },
        ];
        assert_eq!(
            choose_mode(&modes, (1280, 720), 25),
            Some(Mode {
                width: 1280,
                height: 720,
                fps: 30,
                pixel: Pixel::Nv12,
            })
        );
    }

    #[test]
    fn nv12_and_yuyv_skip_padded_row_stride() {
        let nv12 = [
            10, 11, 12, 13, 255, 255, 255, 255, // Y row 0 + padding
            20, 21, 22, 23, 255, 255, 255, 255, // Y row 1 + padding
            40, 180, 50, 190, 255, 255, 255, 255, // UV row 0 + padding
        ];
        let picture = to_i420_with_stride(Pixel::Nv12, &nv12, 4, 2, 8).unwrap();
        assert_eq!(picture.y, [10, 11, 12, 13, 20, 21, 22, 23]);
        assert_eq!(picture.u, [40, 50]);
        assert_eq!(picture.v, [180, 190]);

        let yuyv = [
            10, 100, 20, 200, 255, 255, 255, 255, // row 0 + padding
            30, 110, 40, 210, 255, 255, 255, 255, // row 1 + padding
        ];
        let picture = to_i420_with_stride(Pixel::Yuyv, &yuyv, 2, 2, 8).unwrap();
        assert_eq!(picture.y, [10, 20, 30, 40]);
        assert_eq!(picture.u, [105]);
        assert_eq!(picture.v, [205]);

        // Undersized caller stride (e.g., pixel width instead of byte stride) clamps safely.
        let packed_yuyv = [10, 100, 20, 200, 30, 110, 40, 210];
        let clamped = to_i420_with_stride(Pixel::Yuyv, &packed_yuyv, 2, 2, 2).unwrap();
        assert_eq!(clamped, picture);
    }

    #[test]
    fn windows_stride_and_bottom_up_helpers() {
        assert_eq!(mf_stride_bytes(0, Pixel::Nv12, 640), 640);
        assert_eq!(mf_stride_bytes(768, Pixel::Nv12, 640), 768);
        assert_eq!(mf_stride_bytes(-1920, Pixel::Bgr, 640), 1920);
        assert_eq!(mf_stride_bytes(0, Pixel::Yuyv, 640), 1280);

        // If MF compacted a padded surface during ConvertToContiguousBuffer, use packed stride.
        assert_eq!(
            effective_stride(Pixel::Nv12, 640, 480, 768, 640 * 480 * 3 / 2),
            640
        );
        // Otherwise preserve the padded row stride.
        assert_eq!(
            effective_stride(Pixel::Nv12, 640, 480, 768, 768 * 480 * 3 / 2),
            768
        );

        let bottom_up = [
            1, 2, 3, 4, 5, 6, 99, 99, // bottom row + padding
            11, 12, 13, 14, 15, 16, 99, 99, // top row + padding
        ];
        let mut scratch = Vec::new();
        let flipped = flip_rows_into(&bottom_up, 8, 2, &mut scratch);
        assert_eq!(
            flipped,
            &[
                11, 12, 13, 14, 15, 16, 99, 99, // top row first
                1, 2, 3, 4, 5, 6, 99, 99, // bottom row second
            ]
        );
    }

    #[test]
    fn scratch_decode_and_scale_matches_fresh_to_i420_across_formats() {
        struct Case<'a> {
            pixel: Pixel,
            data: &'a [u8],
            width: usize,
            height: usize,
            stride: usize,
            out_size: (usize, usize),
        }

        let nv12_4x4 = [
            10, 11, 12, 13, 250, 250, //
            20, 21, 22, 23, 250, 250, //
            30, 31, 32, 33, 250, 250, //
            40, 41, 42, 43, 250, 250, //
            60, 180, 70, 190, 250, 250, //
            80, 200, 90, 210, 250, 250, //
        ];
        let yuyv_4x4 = [
            10, 100, 20, 200, 30, 120, 40, 220, 255, 255, //
            12, 104, 22, 204, 32, 124, 42, 224, 255, 255, //
            14, 108, 24, 208, 34, 128, 44, 228, 255, 255, //
            16, 112, 26, 212, 36, 132, 46, 232, 255, 255, //
        ];
        let bgr_6x4: Vec<u8> = (0..(6 * 3 + 2) * 4)
            .map(|i| ((i * 37) % 256) as u8)
            .collect();
        let nv12_2x2 = [5, 6, 7, 8, 90, 170];

        let cases = [
            Case {
                pixel: Pixel::Nv12,
                data: &nv12_4x4,
                width: 4,
                height: 4,
                stride: 6,
                out_size: (2, 2),
            },
            Case {
                pixel: Pixel::Yuyv,
                data: &yuyv_4x4,
                width: 4,
                height: 4,
                stride: 10,
                out_size: (4, 4),
            },
            Case {
                pixel: Pixel::Bgr,
                data: &bgr_6x4,
                width: 6,
                height: 4,
                stride: 20,
                out_size: (4, 2),
            },
            Case {
                pixel: Pixel::Nv12,
                data: &nv12_2x2,
                width: 2,
                height: 2,
                stride: 2,
                out_size: (2, 2),
            },
        ];

        let mut scratch = DecodeScratch::default();
        for case in cases {
            let Case {
                pixel,
                data,
                width,
                height,
                stride,
                out_size,
            } = case;
            let out_len = out_size.0 * out_size.1 * 3 / 2;
            let mut expected = vec![0; out_len];
            let fresh = to_i420_with_stride(pixel, data, width, height, stride).unwrap();
            fresh.scale_into(out_size, &mut expected);

            let mut actual = vec![0; out_len];
            let ok = to_i420_into(pixel, data, width, height, stride, &mut scratch.i420);
            assert!(ok);
            scratch
                .i420
                .scale_into_scratch(out_size, &mut actual, &mut scratch.columns);
            assert_eq!(actual, expected);
        }
    }
}
