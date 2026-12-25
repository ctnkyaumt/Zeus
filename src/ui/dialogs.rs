//! Shortcuts, account, linking, contact, and chat dialogs.

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, pos2, vec2};

use super::controls;
use crate::app::App;
use crate::model::{Action, ChatFilter, Dialog, ForwardCategory, ForwardTab};
use crate::theme::{self, Icon};

pub fn show(app: &mut App, ctx: &egui::Context) {
    let id = egui::Id::new("dialog");
    let Some(dialog) = app.dialog.clone() else {
        return;
    };
    // The reaction list is a small popup at the pill, not a modal.
    if let Dialog::Reactions { chat, message } = &dialog {
        super::reaction_list::popup(app, ctx, chat, message);
        return;
    }
    let palette = app.palette;
    let frame = Frame::new()
        .fill(palette.menu_glass())
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS_DIALOG))
        .inner_margin(Margin::same(if matches!(dialog, Dialog::Forward { .. }) {
            12
        } else {
            22
        }))
        .shadow(palette.modal_shadow());
    // Under the backdrop and the dialog, the window behind it frosted.
    let frost = super::widgets::Frost::reserve(
        ctx,
        egui::LayerId::new(egui::Order::Foreground, id),
        theme::RADIUS_DIALOG,
    );
    let mut content = None;
    let response = egui::Modal::new(id)
        .frame(frame)
        .backdrop_color(palette.shadow)
        .show(ctx, |ui| {
            ui.set_width(match dialog {
                Dialog::Shortcuts => shortcuts_width(ui.ctx().content_rect().width()),
                Dialog::About => 380.0,
                Dialog::ConfirmUnlink => 380.0,
                Dialog::ConfirmRemoveAccount(_) => 380.0,
                Dialog::ConfirmClearMediaCache(_) => 380.0,
                Dialog::ConfirmLeaveGroup(_) => 380.0,
                Dialog::PairWithPhone => 380.0,
                Dialog::NewContact => 380.0,
                Dialog::NewChat | Dialog::AddGroupMembers(_) if app.new_group.is_some() => {
                    420.0_f32.min((ui.ctx().content_rect().width() - 48.0).max(1.0))
                }
                Dialog::NewChat => 420.0,
                Dialog::UnlockLockedChats | Dialog::ConfirmLockChat(_) => 380.0,
                Dialog::ConfirmBlock { .. } => 380.0,
                Dialog::BlockedContacts => 420.0,
                Dialog::ConfirmDeleteChat(_) | Dialog::JoinGroup | Dialog::ConfirmStartOver => {
                    380.0
                }
                Dialog::ConfirmClearChat(_) => 380.0,
                Dialog::ExportChat { .. } => {
                    380.0_f32.min((ui.ctx().content_rect().width() - 48.0).max(180.0))
                }
                Dialog::ConfirmDeleteMessage { .. } | Dialog::ConfirmDeleteSelection { .. } => {
                    380.0
                }
                Dialog::ConfirmRemoveStickerPack { .. } => 380.0,
                Dialog::StickerPack => 420.0,
                Dialog::StickerMaker => 400.0,
                Dialog::Forward { .. } => {
                    let width = ui.ctx().content_rect().width();
                    (width * 0.6)
                        .clamp(420.0, 760.0)
                        .min((width - 48.0).max(1.0))
                }
                Dialog::CreatePoll(_) => 420.0,
                Dialog::SendLocation(_) => 420.0,
                Dialog::PollResults { .. }
                | Dialog::InteractiveList { .. }
                | Dialog::MessageInfo { .. } => {
                    420.0_f32.min((ui.ctx().content_rect().width() - 64.0).max(180.0))
                }
                Dialog::Labels => 460.0,
                Dialog::Reactions { .. } => 290.0,
                Dialog::AddGroupMembers(_) => 420.0,
                Dialog::ConfirmResetInviteLink(_)
                | Dialog::ConfirmRemoveMember { .. }
                | Dialog::ConfirmCallWithoutProxy { .. }
                | Dialog::ConfirmJoinCallLink { .. } => 380.0,
            });
            ui.spacing_mut().item_spacing.y = 8.0;
            match dialog {
                Dialog::CreatePoll(chat) => super::polls::create(app, ui, &chat),
                Dialog::SendLocation(chat) => super::locations::send(app, ui, &chat),
                Dialog::PollResults { chat, message } => {
                    super::polls::results(app, ui, &chat, &message)
                }
                Dialog::InteractiveList {
                    chat,
                    message,
                    button,
                } => interactive_list(app, ui, &chat, &message, button),
                Dialog::Labels => super::labels::manager(app, ui, &palette),
                Dialog::Shortcuts => shortcuts(app, ui),
                Dialog::About => about(app, ui),
                Dialog::ConfirmUnlink => confirm_unlink(app, ui),
                Dialog::ConfirmRemoveAccount(id) => confirm_remove(app, ui, id),
                Dialog::ConfirmClearMediaCache(id) => confirm_clear_media(app, ui, id),
                Dialog::ConfirmLeaveGroup(id) => confirm_leave_group(app, ui, &id),
                Dialog::PairWithPhone => pair_with_phone(app, ui),
                Dialog::NewContact => new_contact(app, ui),
                Dialog::NewChat => new_chat(app, ui),
                Dialog::UnlockLockedChats => unlock_locked_chats(app, ui),
                Dialog::ConfirmLockChat(id) => confirm_lock_chat(app, ui, &id),
                Dialog::BlockedContacts => super::blocking::list(app, ui),
                Dialog::ConfirmBlock { chat, blocked, .. } => {
                    super::blocking::confirmation(app, ui, &chat, blocked)
                }
                Dialog::ConfirmDeleteChat(id) => confirm_delete_chat(app, ui, &id),
                Dialog::ConfirmClearChat(id) => confirm_clear_chat(app, ui, &id),
                Dialog::ExportChat {
                    chat,
                    include_media,
                } => super::chat_export::show(app, ui, &chat, include_media),
                Dialog::ConfirmDeleteMessage {
                    chat,
                    message,
                    for_everyone,
                } => confirm_delete_message(app, ui, &chat, &message, for_everyone),
                Dialog::ConfirmRemoveStickerPack { name, dir } => {
                    confirm_remove_sticker_pack(app, ui, &name, dir)
                }
                Dialog::ConfirmDeleteSelection {
                    chat,
                    messages,
                    for_everyone,
                } => {
                    confirm_delete_messages(app, ui, &chat, &messages, for_everyone, true);
                }
                Dialog::Forward { messages, .. } => forward(app, ui, &messages),
                Dialog::JoinGroup => join_group(app, ui),
                Dialog::ConfirmStartOver => confirm_start_over(app, ui),
                Dialog::StickerPack => sticker_pack(app, ui),
                Dialog::StickerMaker => sticker_maker(app, ui),
                Dialog::Reactions { chat, message } => {
                    super::reaction_list::show(app, ui, &chat, &message)
                }
                Dialog::MessageInfo { chat, message } => {
                    super::message_info::show(app, ui, &chat, &message)
                }
                Dialog::AddGroupMembers(_) => {
                    if app.new_group.is_some() {
                        super::new_group::show(app, ui);
                    } else {
                        app.actions.push(Action::CloseDialog);
                    }
                }
                Dialog::ConfirmResetInviteLink(chat) => confirm_reset_invite_link(app, ui, &chat),
                Dialog::ConfirmRemoveMember { chat, member } => {
                    confirm_remove_member(app, ui, &chat, &member)
                }
                Dialog::ConfirmCallWithoutProxy { chat, video, proxy } => {
                    confirm_call_without_proxy(app, ui, chat, video, proxy)
                }
                Dialog::ConfirmJoinCallLink {
                    token,
                    video,
                    proxy,
                } => confirm_join_call_link(app, ui, token, video, proxy),
            }
            content = Some(ui.min_rect());
        });
    if let Some(content) = content {
        let outline = frame.widget_rect(content);
        frost.place(outline);
        // Eases in about its middle as a panel, and leaves the same way.
        super::closing::surface(
            ctx,
            egui::LayerId::new(egui::Order::Foreground, id),
            outline.center(),
            theme::MOTION_PANEL,
        );
    }
    #[cfg(any(test, feature = "demo"))]
    if matches!(app.dialog, Some(Dialog::Forward { .. })) {
        ctx.data_mut(|data| {
            data.insert_temp(
                egui::Id::new(("forward-layout", "modal")),
                response.response.rect,
            )
        });
    }
    if response.should_close() {
        app.actions.push(Action::CloseDialog);
    }
}

fn interactive_list(app: &mut App, ui: &mut egui::Ui, chat: &str, message: &str, button: usize) {
    use super::widgets;
    use crate::model::{Content, InteractiveAction};

    let palette = app.palette;
    let row = app
        .conversations
        .get(chat)
        .and_then(|c| c.message(message))
        .cloned();
    let selected = row.as_ref().and_then(|row| match &row.content {
        Content::Interactive {
            card: Some(card), ..
        } => card.buttons.get(button),
        _ => None,
    });
    ui.horizontal(|ui| {
        let default_label = crate::i18n::gettext(app.locale, "Choose an option");
        let label = selected.map_or(default_label.as_ref(), |button| button.label.as_str());
        let heading = widgets::line(
            ui,
            label,
            theme::semibold(theme::TEXT_TITLE),
            palette.text,
            (ui.available_width() - 36.0).max(1.0),
            2,
        );
        let (rect, _) = ui.allocate_exact_size(heading.size(), Sense::hover());
        heading.paint(ui, rect.min, palette.text);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::icon_button(
                ui,
                Icon::X,
                16.0,
                palette.secondary,
                palette.text,
                &crate::i18n::gettext(app.locale, "Close"),
            )
            .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
    let Some(InteractiveAction::Select(options)) = selected.map(|button| &button.action) else {
        widgets::rich_text(
            ui,
            &crate::i18n::gettext(app.locale, "This list is no longer available."),
            theme::regular(theme::TEXT_BODY),
            palette.secondary,
        );
        return;
    };
    let available = row.as_ref().is_some_and(|row| !row.from_me && !row.edited)
        && app.chat(chat).is_some_and(|chat| chat.can_send());
    let pending = app
        .interactive_sending
        .contains(&(chat.to_owned(), message.to_owned()));
    let enabled = available && app.link.is_connected() && !pending;
    if !enabled {
        let reason = if !available {
            crate::i18n::gettext(app.locale, "This list can no longer receive replies.")
        } else if pending {
            crate::i18n::gettext(app.locale, "Sending reply…")
        } else {
            crate::i18n::gettext(app.locale, "Connect to WhatsApp to reply")
        };
        widgets::rich_text(
            ui,
            &reason,
            theme::regular(theme::TEXT_CONTROL),
            palette.secondary,
        );
    }
    ui.add_space(crate::theme::SPACE_S);
    let height = (ui.ctx().content_rect().height() - 200.0).clamp(100.0, 420.0);
    egui::ScrollArea::vertical()
        .id_salt(("interactive-list", chat, message, button))
        .max_height(height)
        .min_scrolled_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                let mut section = "";
                for (choice, option) in options.iter().enumerate() {
                    if section != option.section {
                        section = &option.section;
                        if !section.is_empty() {
                            ui.add_space(crate::theme::SPACE_S);
                            widgets::rich_text(
                                ui,
                                section,
                                theme::semibold(theme::TEXT_CAPTION),
                                palette.secondary,
                            );
                            ui.add_space(crate::theme::SPACE_XS);
                        }
                    }
                    let id = super::conversation::bubble_id(chat, message).with((
                        "interactive-option",
                        button,
                        choice,
                    ));
                    if interactive_option(ui, &palette, option, id).clicked() {
                        app.actions.push(Action::ReplyInteractive {
                            chat: chat.to_owned(),
                            message: message.to_owned(),
                            button,
                            choice: Some(choice),
                        });
                        app.actions.push(Action::CloseDialog);
                    }
                }
            });
        });
}

/// List choices preserve emoji and wrap their descriptions without clipping.
fn interactive_option(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    option: &crate::model::InteractiveOption,
    id: egui::Id,
) -> egui::Response {
    let width = ui.available_width().max(1.0);
    let title = super::widgets::line(
        ui,
        &option.title,
        theme::medium(theme::TEXT_BODY),
        palette.text,
        (width - 52.0).max(1.0),
        2,
    );
    let description = (!option.description.is_empty()).then(|| {
        super::widgets::line(
            ui,
            &option.description,
            theme::regular(theme::TEXT_CAPTION),
            palette.secondary,
            (width - 52.0).max(1.0),
            3,
        )
    });
    let height =
        (title.size().y + description.as_ref().map_or(0.0, |line| line.size().y + 4.0) + 20.0)
            .max(60.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &option.title)
    });
    ui.ctx().data_mut(|data| data.insert_temp(id, rect));
    if ui.is_enabled() && (response.hovered() || response.has_focus()) {
        ui.painter().rect_filled(
            rect,
            8.0,
            palette
                .text
                .gamma_multiply(if response.is_pointer_button_down_on() {
                    0.10
                } else {
                    0.06
                }),
        );
    }
    ui.painter().circle_stroke(
        egui::pos2(rect.right() - 18.0, rect.center().y),
        7.0,
        Stroke::new(1.5, palette.secondary),
    );
    theme::reveal_focus(&response);
    let pos = rect.min + vec2(10.0, 10.0);
    title.paint(ui, pos, palette.text);
    if let Some(description) = description {
        description.paint(ui, pos + vec2(0.0, title.size().y + 4.0), palette.secondary);
    }
    if ui.is_enabled() {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

fn unlock_locked_chats(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let setup = app.settings.chat_lock_code_hash.is_none();
    let title_text = if setup {
        crate::i18n::gettext(app.locale, "Set up locked chats")
    } else {
        crate::i18n::gettext(app.locale, "Locked chats")
    };
    title(ui, app, &title_text);
    let desc_text = if setup {
        crate::i18n::gettext(
            app.locale,
            "Choose a local code to open the Locked tab. It is separate from your phone's code. This hides chats in Zeus, it does not add another encryption layer.",
        )
    } else {
        crate::i18n::gettext(
            app.locale,
            "Enter your local Zeus code. Leaving the Locked tab or closing the window locks it again.",
        )
    };
    theme::paragraph(
        ui,
        desc_text.as_ref(),
        theme::regular(theme::TEXT_CONTROL),
        palette.secondary,
    );
    let entry_id = ui.make_persistent_id("locked-code");
    let confirm_id = ui.make_persistent_id("locked-code-confirm");
    // TextEdit consumes Enter while surrendering focus. Capture and consume
    // it before drawing either editor instead of looking for it afterwards.
    let mut submit = ui
        .memory(|memory| memory.has_focus(entry_id) || (setup && memory.has_focus(confirm_id)))
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let local_code_hint = crate::i18n::gettext(app.locale, "Local code");
    let entry = controls::Field::new(&mut app.chat_lock_entry)
        .id(entry_id)
        .password()
        .hint(local_code_hint.as_ref())
        .width(f32::INFINITY)
        .show(ui, &app.palette);
    // Once, when the dialog opens. Doing it whenever nothing is focused
    // takes Tab back from Confirm in the same frame it was handed over.
    let primed = ui.id().with("locked-code-primed");
    if !ui.data(|data| data.get_temp::<bool>(primed).unwrap_or(false)) {
        ui.data_mut(|data| data.insert_temp(primed, true));
        entry.request_focus();
    }
    if setup {
        let confirm_code_hint = crate::i18n::gettext(app.locale, "Confirm code");
        controls::Field::new(&mut app.chat_lock_confirm)
            .id(confirm_id)
            .password()
            .hint(confirm_code_hint.as_ref())
            .width(f32::INFINITY)
            .show(ui, &app.palette);
    }
    if app.chat_lock_error {
        theme::paragraph(
            ui,
            crate::i18n::gettext(app.locale, "That code did not match. Try again."),
            theme::regular(theme::TEXT_CONTROL),
            palette.danger,
        );
    }
    let ready = !app.chat_lock_entry.trim().is_empty()
        && (!setup || app.chat_lock_entry.trim() == app.chat_lock_confirm.trim());
    ui.horizontal(|ui| {
        let button_label = if setup {
            crate::i18n::gettext(app.locale, "Set code and open")
        } else {
            crate::i18n::gettext(app.locale, "Open locked chats")
        };
        submit |= ui
            .add_enabled_ui(ready, |ui| {
                theme::pill_button(ui, &palette, &button_label, true)
            })
            .inner
            .clicked();
        if theme::pill_button(
            ui,
            &palette,
            &crate::i18n::gettext(app.locale, "Cancel"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::CloseDialog);
        }
    });
    if submit && ready {
        let code = std::mem::take(&mut app.chat_lock_entry);
        app.actions.push(if setup {
            Action::CreateChatLockCode(code)
        } else {
            Action::UnlockLockedFolder(code)
        });
    }
}

fn confirm_lock_chat(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let palette = app.palette;
    title(
        ui,
        app,
        &crate::i18n::gettext(app.locale, "Lock this chat?"),
    );
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            app.locale,
            "This moves the chat to the Locked tab, hiding it from the normal chat list, search, unread badges, and notifications. The lock status also syncs to your phone. Open Locked with a separate local Zeus code to read it. Sending from locked chats is not supported yet.",
        ),
        theme::regular(theme::TEXT_CONTROL),
        palette.secondary,
    );
    ui.horizontal(|ui| {
        if theme::pill_button(
            ui,
            &palette,
            &crate::i18n::gettext(app.locale, "Lock chat"),
            true,
        )
        .clicked()
        {
            app.actions.push(Action::SetLocked(id.to_owned(), true));
            app.actions.push(Action::CloseDialog);
            if app.settings.chat_lock_code_hash.is_none() {
                app.actions.push(Action::OpenLockedFolder);
            }
        }
        if theme::pill_button(
            ui,
            &palette,
            &crate::i18n::gettext(app.locale, "Cancel"),
            false,
        )
        .clicked()
        {
            app.actions.push(Action::CloseDialog);
        }
    });
}

fn new_chat(app: &mut App, ui: &mut egui::Ui) {
    // Making a group turns the same dialog into its steps.
    if app.new_group.is_some() {
        super::new_group::show(app, ui);
        return;
    }
    let palette = app.palette;
    title(ui, app, &crate::i18n::gettext(app.locale, "New chat"));
    let width = ui.available_width();
    let search_hint = crate::i18n::gettext(app.locale, "Search contacts");
    let field = egui::Id::new("new-chat-search");
    // Enter opens the first match the list highlights. It is taken before
    // the field reads the key, so the field does not lose focus first. The
    // matches are worked out after the field, so they include this frame's
    // typing.
    let open_first = !app.new_chat_search.trim().is_empty()
        && ui.memory(|memory| memory.has_focus(field))
        && ui.input_mut(|input| super::keys::take_plain(input, egui::Key::Enter));
    let search = super::widgets::search_field(
        ui,
        &palette,
        field,
        &mut app.new_chat_search,
        &search_hint,
        width,
    );
    if ui.memory(|memory| memory.focused().is_none()) {
        search.request_focus();
    }
    let needle = crate::util::search_key(app.new_chat_search.trim());
    let contacts = contact_choices(app, &needle);
    let offer_self = app.offers_self(&needle);
    if let Some(id) = contacts
        .first()
        .filter(|_| open_first && !needle.is_empty())
    {
        let name = app.display_name(id);
        app.actions.push(Action::StartChat {
            id: id.clone(),
            name,
            dismiss_dialog: true,
        });
    }
    // The list is as tall as its rows, up to the space the dialog has, so a
    // search with few matches gives a short list and many give a full one.
    // Its height comes from this frame's rows, not last frame's size.
    let listed = if contacts.is_empty() && !offer_self {
        1
    } else {
        contacts.len() + usize::from(offer_self)
    };
    // New group, Add contact and ourselves come before the contacts.
    let head = 2 + usize::from(offer_self);
    let rows = 2 + listed;
    let spacing = ui.spacing().item_spacing.y;
    let content_height = rows as f32 * theme::ROW_HEIGHT + (rows - 1) as f32 * spacing;
    let room = (ui.ctx().content_rect().height() - 280.0).clamp(100.0, 420.0);
    let list_height = content_height.min(room);
    let mut area = egui::ScrollArea::vertical()
        .id_salt("new-chat-contacts")
        .max_height(list_height)
        .auto_shrink([false, true]);
    // The first match is scrolled into view once each time it changes, so
    // Enter never opens a chat the list has scrolled past. Scrolling again
    // every frame would fight the reader. It is done here rather than by the
    // row, which is not drawn while it is out of view.
    let revealed = egui::Id::new("new-chat-revealed");
    let first = contacts.first().filter(|_| !needle.is_empty()).cloned();
    if ui.ctx().data(|data| data.get_temp::<String>(revealed)) != first {
        if first.is_some() {
            let middle = head as f32 * (theme::ROW_HEIGHT + spacing) + theme::ROW_HEIGHT / 2.0;
            area = area.vertical_scroll_offset(
                (middle - list_height / 2.0).clamp(0.0, (content_height - list_height).max(0.0)),
            );
        }
        ui.ctx().data_mut(|data| match first {
            Some(first) => {
                data.insert_temp(revealed, first);
            }
            None => data.remove::<String>(revealed),
        });
    }
    // Only the rows in view are laid out: a contact book holds thousands.
    area.show_rows(ui, theme::ROW_HEIGHT, rows, |ui, range| {
        for row in range {
            match row {
                // New group and Add contact head the list, then "Message
                // yourself", as on the phone.
                0 => {
                    let label = crate::i18n::gettext(app.locale, "New group");
                    if super::chats::action_row(app, ui, Icon::Users, &label).clicked() {
                        app.actions.push(Action::StartNewGroup);
                    }
                }
                1 => {
                    let label = crate::i18n::gettext(app.locale, "Add contact");
                    if super::chats::action_row(app, ui, Icon::Plus, &label).clicked() {
                        app.actions.push(Action::ShowDialog(Dialog::NewContact));
                    }
                }
                2 if offer_self => super::chats::self_row(app, ui),
                _ => {
                    let Some(id) = contacts.get(row - head) else {
                        theme::text(
                            ui,
                            crate::i18n::gettext(app.locale, "No matching contacts"),
                            theme::regular(theme::TEXT_CONTROL),
                            palette.secondary,
                        );
                        continue;
                    };
                    let selected = row == head && !needle.is_empty();
                    ui.push_id(id, |ui| super::chats::contact_row(app, ui, id, selected));
                }
            }
        }
    });
}

/// The people New chat and New call offer, by name: the contacts and the
/// one-to-one chats, without ourselves or a locked chat, matching `needle`
/// (a `search_key`) by name or number.
pub(super) fn contact_choices(app: &App, needle: &str) -> Vec<String> {
    use std::collections::HashMap;

    let me = app.me.as_deref();
    let chats: HashMap<&str, &crate::model::Chat> = app
        .chats
        .iter()
        .map(|chat| (chat.id.as_str(), chat))
        .collect();
    let mut choices: Vec<(String, String)> = Vec::new();
    let mut consider =
        |id: &str, contact: Option<&crate::model::Contact>, chat: Option<&crate::model::Chat>| {
            let Some(phone) = crate::model::phone_of(id) else {
                return;
            };
            if me == Some(id) || chat.is_some_and(|chat| chat.locked) {
                return;
            }
            let display = contact
                .and_then(|contact| contact.full_name.as_deref())
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    contact
                        .and_then(|contact| contact.push_name.as_deref())
                        .filter(|name| !name.is_empty())
                        .map(|name| format!("~{name}"))
                })
                .or_else(|| {
                    chat.filter(|chat| {
                        !chat.name.is_empty() && !crate::model::is_number_only(&chat.name)
                    })
                    .map(|chat| chat.name.clone())
                });
            let key = match &display {
                Some(name) => app.folded_key(name),
                None => format!("+{phone}"),
            };
            if !needle.is_empty() {
                let named = display.is_some() && key.contains(needle);
                let matched_phone = if display.is_some() {
                    phone.contains(needle)
                } else {
                    phone_fallback_matches(app, phone, needle)
                };
                if !named && !matched_phone {
                    return;
                }
            }
            choices.push((key, id.to_owned()));
        };
    for contact in app.contacts.values() {
        consider(
            &contact.id,
            Some(contact),
            chats.get(contact.id.as_str()).copied(),
        );
    }
    for chat in &app.chats {
        if chat.kind == crate::model::ChatKind::Direct && !app.contacts.contains_key(&chat.id) {
            consider(&chat.id, None, Some(chat));
        }
    }
    // People of one name keep one order: the contacts come from a hash map.
    choices.sort_unstable();
    choices.into_iter().map(|(_, id)| id).collect()
}

/// Whether an unnamed phone contact matches `needle` by its displayed number.
/// Digit queries need no formatting; a formatted query formats only numbers
/// whose raw digits contain its digit words in order.
fn phone_fallback_matches(app: &App, phone: &str, needle: &str) -> bool {
    if phone.contains(needle) || needle == "+" {
        return true;
    }
    if !needle
        .chars()
        .all(|c| c.is_ascii_digit() || c.is_whitespace() || c.is_ascii_punctuation())
    {
        return false;
    }
    let mut rest = phone;
    for part in needle.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation()) {
        if part.is_empty() {
            continue;
        }
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return false;
        }
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    let formatted = crate::util::phone(phone);
    app.text_matches(&formatted, needle)
}

/// Draws recipient selection or, for two or more recipients, their
/// confirmation. A single recipient is forwarded to without one.
fn forward(app: &mut App, ui: &mut egui::Ui, messages: &[String]) {
    let palette = app.palette;
    ui.spacing_mut().item_spacing.y = 4.0;
    let height = ui.ctx().content_rect().height();
    ui.set_height(
        (height * 0.8)
            .clamp(300.0, 800.0)
            .min((height - 48.0).max(1.0)),
    );
    let heading = if messages.len() == 1 {
        crate::i18n::gettext(app.locale, "Forward message").into_owned()
    } else {
        crate::i18n::ngettext(
            app.locale,
            "Forward {count} message",
            "Forward {count} messages",
            messages.len() as u32,
        )
        .replace("{count}", &messages.len().to_string())
    };
    title(ui, app, &heading);
    // Lay out the real footer first, upwards from the bottom. Wrapped notes
    // and translated buttons then leave exactly their measured room for the
    // list, rather than relying on a guessed header/footer height.
    // The tabs, search and a sliver of the list stay above that note: a
    // long translation or pacing note in a short window must not collapse the list.
    let available = ui.available_rect_before_wrap();
    let show_heading = !app.forward_reviewing && available.height() >= 200.0;
    let keep_above = if app.forward_reviewing {
        48.0
    } else if show_heading {
        30.0 + 38.0 + 20.0 + 20.0
    } else {
        30.0 + 38.0 + 20.0
    };
    let footer_top = (available.top() + keep_above).min(available.bottom());
    let mut footer = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("forward-footer")
            .max_rect(Rect::from_min_max(
                pos2(available.left(), footer_top),
                available.max,
            ))
            .layout(Layout::bottom_up(Align::Min)),
    );
    forward_footer(app, &mut footer);
    let mut footer_rect = footer.min_rect();
    // The note can lay out taller than the footer area. Keep the list's
    // reserved band; the stored footer starts where that band ends.
    footer_rect.set_top(footer_rect.top().max(footer_top));
    #[cfg(any(test, feature = "demo"))]
    ui.ctx().data_mut(|data| {
        data.insert_temp(egui::Id::new(("forward-layout", "footer")), footer_rect)
    });
    if app.forward_reviewing {
        theme::text(
            ui,
            crate::i18n::gettext(app.locale, "Forward to these chats?"),
            theme::regular(theme::TEXT_BODY),
            palette.secondary,
        );
        ui.add_space(crate::theme::SPACE_XS);
        let list = egui::ScrollArea::vertical()
            .id_salt("forward-review")
            .max_height((footer_rect.top() - ui.cursor().top() - 4.0).max(1.0))
            .min_scrolled_height(0.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = FORWARD_ROW_GAP;
                for id in app.forward_recipients.clone() {
                    if let Some((title, is_channel, is_group)) = app
                        .chat(&id)
                        .map(|chat| (app.chat_title(chat), chat.is_channel(), chat.is_group()))
                    {
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), FORWARD_REVIEW_ROW),
                            Sense::hover(),
                        );
                        forward_row_contents(
                            app,
                            ui,
                            rect,
                            &id,
                            is_channel,
                            is_group,
                            &title,
                            palette.text,
                            36.0,
                        );
                    }
                }
            });
        #[cfg(any(test, feature = "demo"))]
        ui.ctx().data_mut(|data| {
            data.insert_temp(egui::Id::new(("forward-layout", "list")), list.inner_rect)
        });
        #[cfg(not(any(test, feature = "demo")))]
        let _ = list;
        return;
    }

    forward_tabs(app, ui);

    let search_hint = match app.forward_tab {
        ForwardTab::Chats => crate::i18n::gettext(app.locale, "Search chats"),
        ForwardTab::Categories => crate::i18n::gettext(app.locale, "Search categories"),
    };
    let width = ui.available_width();
    let search = super::widgets::search_field(
        ui,
        &palette,
        egui::Id::new("forward-search"),
        &mut app.forward_search,
        search_hint.as_ref(),
        width,
    );
    if ui.memory(|memory| memory.focused().is_none()) {
        search.request_focus();
    }

    match app.forward_tab {
        ForwardTab::Chats => forward_chats(app, ui, footer_rect, show_heading),
        ForwardTab::Categories => forward_categories(app, ui, footer_rect, show_heading),
    }
}

fn forward_tabs(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let chats_label = crate::i18n::gettext(app.locale, "Chats");
    let categories_label = crate::i18n::gettext(app.locale, "Categories");
    let font = theme::medium(theme::TEXT_CONTROL);
    let max_label = [chats_label.as_ref(), categories_label.as_ref()]
        .into_iter()
        .map(|text| {
            ui.painter()
                .layout_no_wrap(text.to_owned(), font.clone(), palette.text)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let pad = 2.0;
    let height = 26.0;
    let seg_width = (max_label + 28.0)
        .max(92.0)
        .min(((ui.available_width() - pad * 2.0) / 2.0).max(40.0));
    let (outer, _) =
        ui.allocate_exact_size(vec2(seg_width * 2.0 + pad * 2.0, height), Sense::hover());
    ui.painter()
        .rect_filled(outer, outer.height() / 2.0, palette.surface);
    ui.painter().rect_stroke(
        outer,
        outer.height() / 2.0,
        Stroke::new(theme::OUTLINE_STROKE, palette.outline),
        egui::StrokeKind::Inside,
    );
    for (index, (tab, label, key)) in [
        (ForwardTab::Chats, chats_label, "chats"),
        (ForwardTab::Categories, categories_label, "categories"),
    ]
    .into_iter()
    .enumerate()
    {
        let rect = Rect::from_min_size(
            outer.min + vec2(pad + seg_width * index as f32, pad),
            vec2(seg_width, height - pad * 2.0),
        );
        let response = ui.interact(rect, ui.id().with(("forward-tab", key)), Sense::click());
        theme::reveal_focus(&response);
        theme::focus_outline(ui, response.id, rect, rect.height() / 2.0);
        let active = app.forward_tab == tab;
        if ui.is_rect_visible(rect) {
            let color = if active {
                ui.painter()
                    .rect_filled(rect, rect.height() / 2.0, palette.accent_fill);
                palette.on_accent
            } else if response.hovered() {
                ui.painter()
                    .rect_filled(rect, rect.height() / 2.0, palette.surface_hover);
                palette.text
            } else {
                palette.secondary
            };
            let line = super::widgets::line(
                ui,
                label.as_ref(),
                font.clone(),
                color,
                (rect.width() - 12.0).max(8.0),
                1,
            );
            line.paint(
                ui,
                pos2(
                    rect.center().x - line.size().x / 2.0,
                    rect.center().y - line.size().y / 2.0,
                ),
                color,
            );
        }
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::RadioButton,
                ui.is_enabled(),
                active,
                label.as_ref(),
            )
        });
        #[cfg(any(test, feature = "demo"))]
        ui.ctx()
            .data_mut(|data| data.insert_temp(egui::Id::new(("forward-tab", key)), rect));
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
            && !active
        {
            app.forward_tab = tab;
        }
    }
}

fn forward_chats(app: &mut App, ui: &mut egui::Ui, footer_rect: Rect, show_heading: bool) {
    let palette = app.palette;
    let needle = crate::util::search_key(app.forward_search.trim());
    // Keep indices so only rows on screen copy chat identifiers.
    let mut chats: Vec<usize> = (0..app.chats.len())
        .filter(|&index| {
            let chat = &app.chats[index];
            forwardable(chat)
                && (needle.is_empty()
                    || forward_matches(app, chat, &forward_title(app, chat), &needle))
        })
        .collect();
    chats.sort_by_key(|&index| std::cmp::Reverse(app.chats[index].last_activity));
    if show_heading && !chats.is_empty() {
        let heading = if needle.is_empty() {
            crate::i18n::gettext(app.locale, "Recent chats")
        } else {
            crate::i18n::gettext(app.locale, "Chats")
        };
        theme::text(
            ui,
            heading.as_ref(),
            theme::semibold(theme::TEXT_CAPTION),
            palette.dim,
        );
    }

    let row_height = FORWARD_ROW + FORWARD_ROW_GAP;
    let max_height = (footer_rect.top() - ui.cursor().top() - 4.0).max(1.0);
    let scroll = egui::ScrollArea::vertical()
        .id_salt("forward-chats")
        .max_height(max_height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false]);
    let list = if chats.is_empty() {
        scroll.show(ui, |ui| {
            ui.add_space(crate::theme::SPACE_XL);
            ui.vertical_centered(|ui| {
                theme::text(
                    ui,
                    crate::i18n::gettext(app.locale, "No writable chats found"),
                    theme::regular(theme::TEXT_BODY),
                    palette.secondary,
                );
            });
        })
    } else {
        scroll.show_rows(ui, row_height, chats.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for &index in &chats[range] {
                let (id, title, is_channel, is_group) = {
                    let chat = &app.chats[index];
                    (
                        chat.id.clone(),
                        forward_title(app, chat),
                        chat.is_channel(),
                        chat.is_group(),
                    )
                };
                let (slot, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::hover());
                let rect = egui::Rect::from_min_size(slot.min, vec2(slot.width(), FORWARD_ROW));
                let response =
                    ui.interact(rect, ui.id().with(("forward-row", &id)), Sense::click());
                theme::reveal_focus(&response);
                let selected = app.forward_recipients.contains(&id);
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        ui.is_enabled(),
                        selected,
                        &title,
                    )
                });
                #[cfg(any(test, feature = "demo"))]
                ui.ctx().data_mut(|data| {
                    data.insert_temp(egui::Id::new(("forward-recipient", &id)), rect)
                });
                let check = egui::Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.center().y),
                    egui::Vec2::splat(28.0),
                );
                let checkbox = ui.interact(
                    check,
                    ui.id().with(("forward-check", &id)),
                    Sense::click(),
                );
                checkbox.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        ui.is_enabled(),
                        selected,
                        &title,
                    )
                });
                if ui.is_rect_visible(rect) {
                    if selected {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(theme::RADIUS),
                            palette.accent.gamma_multiply(0.14),
                        );
                    } else if response.hovered() || checkbox.hovered() {
                        ui.painter().rect_filled(
                            rect,
                            egui::CornerRadius::same(theme::RADIUS),
                            palette.surface_hover,
                        );
                    }
                    forward_row_contents(
                        app,
                        ui,
                        rect,
                        &id,
                        is_channel,
                        is_group,
                        &title,
                        palette.text,
                        42.0,
                    );
                    let state = if selected {
                        CheckState::Checked
                    } else {
                        CheckState::Unchecked
                    };
                    check_circle(ui, &palette, check.center(), state, false);
                }
                let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
                if response.clicked() || checkbox.clicked() {
                    app.actions.push(Action::ToggleForwardRecipient(id));
                }
            }
        })
    };
    #[cfg(any(test, feature = "demo"))]
    ui.ctx().data_mut(|data| {
        data.insert_temp(egui::Id::new(("forward-layout", "list")), list.inner_rect)
    });
    #[cfg(not(any(test, feature = "demo")))]
    let _ = list;
}

enum CategoryBadge {
    Color(egui::Color32),
    Icon(Icon),
}

struct ForwardCategoryRow {
    category: ForwardCategory,
    name: String,
    badge: CategoryBadge,
    total: usize,
    picked: usize,
}

#[cfg(any(test, feature = "demo"))]
fn forward_category_key(category: &ForwardCategory) -> String {
    match category {
        ForwardCategory::Custom(id) => format!("custom:{id}"),
        ForwardCategory::Favorites => "favorites".to_owned(),
        ForwardCategory::Groups => "groups".to_owned(),
    }
}

fn forward_categories(app: &mut App, ui: &mut egui::Ui, footer_rect: Rect, show_heading: bool) {
    let palette = app.palette;
    let needle = crate::util::search_key(app.forward_search.trim());
    let mut candidates = Vec::with_capacity(app.labels.len() + 2);
    for label in &app.labels {
        candidates.push((
            ForwardCategory::Custom(label.id.clone()),
            label.name.clone(),
            CategoryBadge::Color(super::labels::color_of(&palette, &label.color_hex)),
        ));
    }
    candidates.push((
        ForwardCategory::Favorites,
        ChatFilter::Favorites.label(app.locale).into_owned(),
        CategoryBadge::Icon(Icon::Heart),
    ));
    candidates.push((
        ForwardCategory::Groups,
        ChatFilter::Groups.label(app.locale).into_owned(),
        CategoryBadge::Icon(Icon::Users),
    ));

    let rows: Vec<ForwardCategoryRow> = candidates
        .into_iter()
        .filter(|(_, name, _)| needle.is_empty() || app.text_matches(name, &needle))
        .map(|(category, name, badge)| {
            let members = app.forward_category_chats(&category);
            let total = members.len();
            let picked = members
                .iter()
                .filter(|id| app.forward_recipients.contains(id))
                .count();
            ForwardCategoryRow {
                category,
                name,
                badge,
                total,
                picked,
            }
        })
        .collect();

    if show_heading && !rows.is_empty() {
        theme::text(
            ui,
            crate::i18n::gettext(app.locale, "Categories").as_ref(),
            theme::semibold(theme::TEXT_CAPTION),
            palette.dim,
        );
    }

    let row_height = FORWARD_ROW + FORWARD_ROW_GAP;
    let max_height = (footer_rect.top() - ui.cursor().top() - 4.0).max(1.0);
    let scroll = egui::ScrollArea::vertical()
        .id_salt("forward-categories")
        .max_height(max_height)
        .min_scrolled_height(0.0)
        .auto_shrink([false, false]);
    let list = if rows.is_empty() {
        scroll.show(ui, |ui| {
            ui.add_space(crate::theme::SPACE_XL);
            ui.vertical_centered(|ui| {
                theme::text(
                    ui,
                    crate::i18n::gettext(app.locale, "No categories found"),
                    theme::regular(theme::TEXT_BODY),
                    palette.secondary,
                );
            });
        })
    } else {
        scroll.show_rows(ui, row_height, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                let (slot, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::hover());
                let rect = egui::Rect::from_min_size(slot.min, vec2(slot.width(), FORWARD_ROW));
                let salt = match &row.category {
                    ForwardCategory::Custom(id) => ("forward-category-row", id.as_str()),
                    ForwardCategory::Favorites => ("forward-category-row", "__favorites"),
                    ForwardCategory::Groups => ("forward-category-row", "__groups"),
                };
                let response = ui.interact(rect, ui.id().with(salt), Sense::click());
                theme::reveal_focus(&response);
                let disabled = row.total == 0;
                let state = if row.total > 0 && row.picked == row.total {
                    CheckState::Checked
                } else if row.picked > 0 {
                    CheckState::Partial
                } else {
                    CheckState::Unchecked
                };
                let all_selected = state == CheckState::Checked;
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        !disabled,
                        all_selected,
                        &row.name,
                    )
                });
                #[cfg(any(test, feature = "demo"))]
                ui.ctx().data_mut(|data| {
                    data.insert_temp(
                        egui::Id::new(("forward-category", forward_category_key(&row.category))),
                        rect,
                    )
                });
                let check = egui::Rect::from_center_size(
                    pos2(rect.right() - 18.0, rect.center().y),
                    egui::Vec2::splat(28.0),
                );
                let check_salt = match &row.category {
                    ForwardCategory::Custom(id) => ("forward-category-check", id.as_str()),
                    ForwardCategory::Favorites => ("forward-category-check", "__favorites"),
                    ForwardCategory::Groups => ("forward-category-check", "__groups"),
                };
                let checkbox = ui.interact(check, ui.id().with(check_salt), Sense::click());
                checkbox.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::Checkbox,
                        !disabled,
                        all_selected,
                        &row.name,
                    )
                });
                if ui.is_rect_visible(rect) {
                    match state {
                        CheckState::Checked => {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(theme::RADIUS),
                                palette.accent.gamma_multiply(0.14),
                            );
                        }
                        CheckState::Partial => {
                            ui.painter().rect_filled(
                                rect,
                                egui::CornerRadius::same(theme::RADIUS),
                                palette.accent.gamma_multiply(0.08),
                            );
                        }
                        CheckState::Unchecked => {
                            if (response.hovered() || checkbox.hovered()) && !disabled {
                                ui.painter().rect_filled(
                                    rect,
                                    egui::CornerRadius::same(theme::RADIUS),
                                    palette.surface_hover,
                                );
                            }
                        }
                    }
                    let side = 42.0;
                    let badge_center = pos2(rect.left() + 10.0 + side / 2.0, rect.center().y);
                    match row.badge {
                        CategoryBadge::Color(color) => {
                            ui.painter().circle_filled(
                                badge_center,
                                side / 2.0,
                                color.gamma_multiply(if disabled { 0.10 } else { 0.18 }),
                            );
                            ui.painter().circle_filled(
                                badge_center,
                                7.0,
                                if disabled {
                                    color.gamma_multiply(0.45)
                                } else {
                                    color
                                },
                            );
                        }
                        CategoryBadge::Icon(icon) => {
                            let fill = if disabled {
                                palette.surface
                            } else {
                                palette.accent.gamma_multiply(0.14)
                            };
                            let tint = if disabled {
                                palette.dim
                            } else {
                                palette.accent
                            };
                            ui.painter().circle_filled(badge_center, side / 2.0, fill);
                            let icon_rect =
                                egui::Rect::from_center_size(badge_center, egui::Vec2::splat(18.0));
                            icon.image(tint, 18.0).paint_at(ui, icon_rect);
                        }
                    }
                    let left = rect.left() + 10.0 + side + 12.0;
                    let text_color = if disabled {
                        palette.secondary
                    } else {
                        palette.text
                    };
                    let sub_color = if disabled {
                        palette.dim
                    } else {
                        palette.secondary
                    };
                    let base = crate::i18n::ngettext(
                        app.locale,
                        "{count} writable chat",
                        "{count} writable chats",
                        row.total as u32,
                    )
                    .replace("{count}", &row.total.to_string());
                    let subtitle = if row.picked > 0 {
                        let picked_text = crate::i18n::gettext(app.locale, "{count} selected")
                            .replace("{count}", &row.picked.to_string());
                        format!("{base} · {picked_text}")
                    } else {
                        base
                    };
                    let max_text = (rect.right() - 44.0 - left).max(0.0);
                    let title_line = super::widgets::line(
                        ui,
                        &row.name,
                        theme::medium(theme::TEXT_BODY),
                        text_color,
                        max_text,
                        1,
                    );
                    let sub_line = super::widgets::line(
                        ui,
                        &subtitle,
                        theme::regular(theme::TEXT_CAPTION),
                        sub_color,
                        max_text,
                        1,
                    );
                    let height = title_line.size().y + 1.0 + sub_line.size().y;
                    let top = rect.center().y - height / 2.0;
                    title_line.paint(ui, pos2(left, top), text_color);
                    sub_line.paint(ui, pos2(left, top + title_line.size().y + 1.0), sub_color);
                    check_circle(ui, &palette, check.center(), state, disabled);
                }
                let response = if disabled {
                    response
                } else {
                    response.on_hover_cursor(egui::CursorIcon::PointingHand)
                };
                if (response.clicked() || checkbox.clicked()) && !disabled {
                    app.actions
                        .push(Action::ToggleForwardCategory(row.category.clone()));
                }
            }
        })
    };
    #[cfg(any(test, feature = "demo"))]
    ui.ctx().data_mut(|data| {
        data.insert_temp(egui::Id::new(("forward-layout", "list")), list.inner_rect)
    });
    #[cfg(not(any(test, feature = "demo")))]
    let _ = list;
}

fn forward_footer(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.spacing_mut().item_spacing.y = 4.0;
    if app.forward_reviewing {
        ui.horizontal(|ui| {
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(app.locale, "Back"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::BackToForwardSelection);
            }
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(app.locale, "Forward"),
                true,
            )
            .clicked()
            {
                app.actions.push(Action::ConfirmForward);
            }
        });
        return;
    }
    let count = app.forward_recipients.len();
    // Keep the action visible even when the translated count needs truncation.
    let (label, action) = if count > 1 {
        (
            crate::i18n::gettext(app.locale, "Review recipients"),
            Action::ReviewForward,
        )
    } else {
        (
            crate::i18n::gettext(app.locale, "Forward"),
            Action::ConfirmForward,
        )
    };
    ui.horizontal(|ui| {
        let button_width = ui
            .painter()
            .layout_no_wrap(
                label.to_string(),
                theme::semibold(theme::TEXT_CONTROL),
                palette.on_accent,
            )
            .size()
            .x
            + 36.0;
        let count_width =
            (ui.available_width() - button_width - ui.spacing().item_spacing.x).max(1.0);
        ui.allocate_ui(vec2(count_width, 20.0), |ui| {
            theme::text(
                ui,
                crate::i18n::ngettext(
                    app.locale,
                    "{count} recipient selected",
                    "{count} recipients selected",
                    count as u32,
                )
                .replace("{count}", &count.to_string()),
                theme::regular(theme::TEXT_BODY),
                palette.secondary,
            );
        });
        let button = ui
            .add_enabled_ui(count > 0, |ui| {
                theme::pill_button(ui, &palette, &label, true)
            })
            .inner;
        if button.clicked() {
            app.actions.push(action);
        }
    });
    // This UI lays out bottom-up: the pacing note sits above the action row.
    if count > crate::model::FORWARD_PACING_THRESHOLD {
        let note = crate::i18n::gettext(
            app.locale,
            "{count} chats: sent sequentially with short pauses to avoid rate limits.",
        )
        .replace("{count}", &count.to_string());
        ui.add(
            egui::Label::new(
                egui::RichText::new(note)
                    .font(theme::regular(theme::TEXT_CAPTION))
                    .color(palette.secondary),
            )
            .wrap(),
        );
    }
}

/// A chat row in the Forward dialog, without its check.
const FORWARD_ROW: f32 = 56.0;
/// A recipient's row in the review step.
const FORWARD_REVIEW_ROW: f32 = 48.0;
/// The space between the dialog's rows.
const FORWARD_ROW_GAP: f32 = 4.0;

/// The avatar and the name of a chat in a Forward dialog row.
#[allow(clippy::too_many_arguments)]
fn forward_row_contents(
    app: &mut App,
    ui: &egui::Ui,
    rect: egui::Rect,
    id: &str,
    is_channel: bool,
    is_group: bool,
    title: &str,
    colour: egui::Color32,
    side: f32,
) {
    let palette = app.palette;
    let avatar = egui::Rect::from_center_size(
        pos2(rect.left() + 10.0 + side / 2.0, rect.center().y),
        egui::Vec2::splat(side),
    );
    let picture = app.avatar(id);
    super::widgets::paint_avatar(ui, &palette, avatar, title, id, picture.as_deref());
    let left = avatar.right() + 12.0;
    let kind = if is_channel {
        Some("Channel")
    } else if is_group {
        Some("Group")
    } else {
        None
    };
    let line = super::widgets::line(
        ui,
        title,
        theme::medium(theme::TEXT_BODY),
        colour,
        (rect.right() - 44.0 - left).max(0.0),
        1,
    );
    let height = line.size().y + kind.map_or(0.0, |_| 17.0);
    let top = rect.center().y - height / 2.0;
    line.paint(ui, pos2(left, top), colour);
    if let Some(kind) = kind {
        ui.painter().text(
            pos2(left, top + line.size().y + 1.0),
            egui::Align2::LEFT_TOP,
            kind,
            theme::regular(theme::TEXT_CAPTION),
            palette.secondary,
        );
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CheckState {
    Unchecked,
    Partial,
    Checked,
}

/// A round check: an outline to tick, a tinted dash when partially chosen, or
/// filled with a check once fully chosen.
fn check_circle(
    ui: &egui::Ui,
    palette: &crate::theme::Palette,
    center: egui::Pos2,
    state: CheckState,
    blocked: bool,
) {
    let radius = 11.0;
    match state {
        CheckState::Checked => {
            ui.painter()
                .circle_filled(center, radius, palette.accent_fill);
            let icon = egui::Rect::from_center_size(center, egui::Vec2::splat(14.0));
            Icon::Check
                .image(palette.on_accent, 14.0)
                .paint_at(ui, icon);
        }
        CheckState::Partial => {
            ui.painter()
                .circle_filled(center, radius, palette.accent.gamma_multiply(0.20));
            ui.painter()
                .circle_stroke(center, radius - 0.75, Stroke::new(1.5, palette.accent));
            let icon = egui::Rect::from_center_size(center, egui::Vec2::splat(14.0));
            Icon::Minus.image(palette.accent, 14.0).paint_at(ui, icon);
        }
        CheckState::Unchecked => {
            let colour = if blocked {
                palette.outline
            } else {
                palette.dim
            };
            ui.painter()
                .circle_stroke(center, radius - 0.75, Stroke::new(1.5, colour));
        }
    }
}

fn forward_title(app: &App, chat: &crate::model::Chat) -> String {
    if let Some(title) = app.forward_titles.borrow().get(&chat.id) {
        return title.clone();
    }
    let title = app.chat_title(chat);
    app.forward_titles
        .borrow_mut()
        .insert(chat.id.clone(), title.clone());
    title
}

/// Whether the forward search `needle` (a `search_key`) finds a chat by the
/// already-built `title`, ignoring case and accents, or by its number.
fn forward_matches(app: &App, chat: &crate::model::Chat, title: &str, needle: &str) -> bool {
    needle.is_empty()
        || app.text_matches(title, needle)
        || chat.phone().is_some_and(|phone| phone.contains(needle))
}

/// Uses the model's send permissions to reject unavailable forwarding
/// destinations. Locked chats stay out: the list shows every chat, and naming
/// one would give the locked folder away.
fn forwardable(chat: &crate::model::Chat) -> bool {
    chat.can_send() && !chat.locked
}

fn title(ui: &mut egui::Ui, app: &mut App, label: &str) {
    let palette = app.palette;
    ui.horizontal(|ui| {
        theme::text(ui, label, theme::bold(theme::TEXT_TITLE), palette.text);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = theme::icon_button(
                ui,
                Icon::X,
                16.0,
                palette.secondary,
                palette.text,
                &crate::i18n::gettext(app.locale, "Close"),
            );
            #[cfg(any(test, feature = "demo"))]
            if matches!(app.dialog, Some(Dialog::Forward { .. })) {
                ui.ctx().data_mut(|data| {
                    data.insert_temp(egui::Id::new(("forward-layout", "close")), close.rect)
                });
            }
            if close.clicked() {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
    ui.add_space(crate::theme::SPACE_XS);
}

/// The shortcuts dialog's width with its two columns, and with one.
const SHORTCUTS_WIDE: f32 = 920.0;
const SHORTCUTS_NARROW: f32 = 540.0;
/// The space between the two columns.
const SHORTCUTS_GUTTER: f32 = 32.0;

/// How wide the shortcuts dialog is in a window `window` wide: two columns
/// where they fit, one otherwise, and never wider than the window.
fn shortcuts_width(window: f32) -> f32 {
    let room = window - 64.0;
    if room >= SHORTCUTS_WIDE {
        SHORTCUTS_WIDE
    } else {
        SHORTCUTS_NARROW.min(room).max(180.0)
    }
}

/// One shortcut: its keys in a column `keys_width` wide, then what it does,
/// wrapped in the room that is left.
fn shortcut_row(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    keys_width: f32,
    keys: &str,
    what: &str,
) {
    ui.horizontal_top(|ui| {
        let rest = (ui.available_width() - keys_width - ui.spacing().item_spacing.x).max(60.0);
        ui.allocate_ui_with_layout(vec2(keys_width, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(keys_width);
            theme::text(
                ui,
                super::keys::label(keys),
                theme::semibold(theme::TEXT_CONTROL),
                palette.text,
            );
        });
        ui.allocate_ui_with_layout(vec2(rest, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(rest);
            theme::paragraph(
                ui,
                what,
                theme::regular(theme::TEXT_CONTROL),
                palette.secondary,
            );
        });
    });
}

fn shortcuts(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    title(
        ui,
        app,
        &crate::i18n::gettext(app.locale, "Keyboard shortcuts"),
    );
    // Reserve enough width for the longest shortcut before laying out the rows.
    let keys_width = super::keys::SHORTCUTS
        .iter()
        .map(|(keys, _)| {
            ui.painter()
                .layout_no_wrap(
                    super::keys::label(keys),
                    theme::semibold(theme::TEXT_CONTROL),
                    egui::Color32::WHITE,
                )
                .size()
                .x
        })
        .fold(0.0, f32::max)
        .ceil();
    // Two columns in a window wide enough for them; whatever the window
    // still cannot show scrolls, so the title and the close button stay.
    let width = ui.available_width();
    let columns = if width >= SHORTCUTS_WIDE { 2 } else { 1 };
    let column = (width - SHORTCUTS_GUTTER * (columns - 1) as f32) / columns as f32;
    let per_column = super::keys::SHORTCUTS.len().div_ceil(columns);
    let height = (ui.ctx().content_rect().height() - 190.0).max(120.0);
    egui::ScrollArea::vertical()
        .id_salt("shortcuts")
        .max_height(height)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = SHORTCUTS_GUTTER;
                for rows in super::keys::SHORTCUTS.chunks(per_column) {
                    ui.allocate_ui_with_layout(
                        vec2(column, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(column);
                            ui.spacing_mut().item_spacing = vec2(18.0, 8.0);
                            for (keys, what) in rows {
                                shortcut_row(ui, &palette, keys_width, keys, what);
                            }
                        },
                    );
                }
            });
        });
}

fn about(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    title(ui, app, &crate::i18n::gettext(app.locale, "About"));
    ui.horizontal(|ui| {
        let (logo, _) = ui.allocate_exact_size(egui::Vec2::splat(44.0), egui::Sense::hover());
        theme::mark(ui, logo.center(), 44.0);
        ui.vertical(|ui| {
            theme::text(ui, "Zeus", theme::bold(theme::TEXT_SECTION), palette.text);
            let version_label = crate::i18n::gettext(app.locale, "Version {version}")
                .replace("{version}", env!("CARGO_PKG_VERSION"));
            theme::text(
                ui,
                version_label,
                theme::regular(theme::TEXT_CONTROL),
                palette.secondary,
            );
        });
    });
    ui.add_space(8.0);
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            app.locale,
            "A Windows-focused native WhatsApp client built with Rust, egui, and whatsapp-rust, forked from Zeus and ZapFast. Automatic updates are disabled and media auto-downloads stay off until enabled; messages remain end-to-end encrypted on this device.",
        ),
        theme::regular(theme::TEXT_CONTROL),
        palette.text,
    );
    ui.add_space(theme::SPACE_S);
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            app.locale,
            "This is an unofficial client. Using it may be against WhatsApp's terms of service and could get an account suspended.",
        ),
        theme::regular(theme::TEXT_CAPTION),
        palette.secondary,
    );
    ui.add_space(8.0);
    ui.horizontal_wrapped(|ui| {
        if theme::link(
            ui,
            crate::i18n::gettext(app.locale, "Source code"),
            theme::medium(theme::TEXT_CONTROL),
            palette.link,
        )
        .clicked()
        {
            app.actions
                .push(Action::OpenUrl(env!("CARGO_PKG_REPOSITORY").to_owned()));
        }
        theme::text(ui, "·", theme::regular(theme::TEXT_CONTROL), palette.dim);
        if theme::link(
            ui,
            crate::i18n::gettext(app.locale, "Releases"),
            theme::medium(theme::TEXT_CONTROL),
            palette.link,
        )
        .clicked()
        {
            app.actions.push(Action::OpenUrl(format!(
                "{}/releases",
                super::widgets::FORK_URL
            )));
        }
        theme::text(ui, "·", theme::regular(theme::TEXT_CONTROL), palette.dim);
        if theme::link(
            ui,
            "whatsapp-rust",
            theme::medium(theme::TEXT_CONTROL),
            palette.link,
        )
        .clicked()
        {
            app.actions.push(Action::OpenUrl(
                "https://github.com/oxidezap/whatsapp-rust".to_owned(),
            ));
        }
    });
    ui.add_space(crate::theme::SPACE_XS);
    if let Some(url) = super::widgets::credit(ui, &palette, app.locale) {
        app.actions.push(Action::OpenUrl(url.to_owned()));
    }
}

/// Formats the localized singular or plural selected-message count.
fn selected_message_count(locale: crate::i18n::Locale, count: usize) -> String {
    crate::i18n::ngettext(
        locale,
        "{count} selected message",
        "{count} selected messages",
        count as u32,
    )
    .replace("{count}", &count.to_string())
}

fn confirm_delete_chat(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let locale = app.locale;
    let name = app.chat(id).map_or_else(
        || crate::i18n::gettext(locale, "this chat").into_owned(),
        |chat| chat.name.clone(),
    );
    let body = crate::i18n::gettext(
        locale,
        "This deletes your chat with {name}, including all messages, on this computer and on your phone. It cannot be undone.",
    )
    .replace("{name}", &name);
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Delete chat?"),
        &[&body],
        &crate::i18n::gettext(locale, "Delete"),
        [Action::DeleteChat(id.to_owned())],
    );
}

fn confirm_clear_chat(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let locale = app.locale;
    let name = app.chat(id).map_or_else(
        || crate::i18n::gettext(locale, "this chat").into_owned(),
        |chat| chat.name.clone(),
    );
    let body = crate::i18n::gettext(
        locale,
        "This clears every message in your chat with {name}, including downloaded media, on this computer and on your phone. The chat itself stays. It cannot be undone.",
    )
    .replace("{name}", &name);
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Clear chat?"),
        &[&body],
        &crate::i18n::gettext(locale, "Clear chat"),
        [Action::ClearChat(id.to_owned())],
    );
}

fn join_group(app: &mut App, ui: &mut egui::Ui) {
    use crate::model::InviteState;
    let palette = app.palette;
    let Some(invite) = app.invite.clone() else {
        app.actions.push(Action::CloseDialog);
        return;
    };
    let (info, joining) = match &invite.state {
        InviteState::Loading => {
            title(ui, app, &crate::i18n::gettext(app.locale, "Group invite"));
            ui.horizontal(|ui| {
                crate::motion::egui_spinner(ui);
                ui.label(
                    egui::RichText::new(crate::i18n::gettext(app.locale, "Looking up the group…"))
                        .color(palette.secondary),
                );
            });
            cancel_row(app, ui);
            return;
        }
        InviteState::Failed(error) => {
            title(ui, app, &crate::i18n::gettext(app.locale, "Group invite"));
            theme::paragraph(ui, error, theme::regular(theme::TEXT_BODY), palette.text);
            cancel_row(app, ui);
            return;
        }
        InviteState::Ready(info) => (info, false),
        InviteState::Joining(info) => (info, true),
    };
    super::widgets::rich_text(
        ui,
        &info.subject,
        theme::semibold(theme::TEXT_SECTION),
        palette.text,
    );
    let members = crate::i18n::ngettext(app.locale, "{} member", "{} members", info.members as u32)
        .replace("{}", &info.members.to_string());
    ui.label(egui::RichText::new(members).color(palette.secondary));
    if let Some(description) = &info.description {
        ui.add_space(crate::theme::SPACE_XS);
        egui::ScrollArea::vertical()
            .max_height(140.0)
            .show(ui, |ui| {
                super::widgets::rich_text(
                    ui,
                    description,
                    theme::regular(theme::TEXT_BODY),
                    palette.text,
                );
            });
    }
    let member = app.chats.iter().any(|chat| chat.id == info.id);
    if info.approval && !member {
        ui.add_space(crate::theme::SPACE_XS);
        theme::paragraph(
            ui,
            crate::i18n::gettext(
                app.locale,
                "An admin must approve your request before you join.",
            ),
            theme::regular(theme::TEXT_CONTROL),
            palette.secondary,
        );
    }
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = match (member, info.approval) {
                (true, _) => crate::i18n::gettext(app.locale, "Open chat"),
                (false, true) => crate::i18n::gettext(app.locale, "Request to join"),
                (false, false) => crate::i18n::gettext(app.locale, "Join group"),
            };
            let button_text = if joining {
                crate::i18n::gettext(app.locale, "Joining…")
            } else {
                label
            };
            let join = ui.add_enabled_ui(!joining, |ui| {
                theme::pill_button(ui, &palette, &button_text, true)
            });
            if join.inner.clicked() {
                app.actions.push(Action::JoinGroup);
            }
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(app.locale, "Cancel"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

fn cancel_row(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(app.locale, "Close"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

/// A sticker pack shared in a chat: its stickers, and a button to add it.
fn sticker_pack(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    let Some((pack, publisher)) = app.sticker_preview.clone() else {
        title(ui, app, &crate::i18n::gettext(locale, "Sticker pack"));
        ui.horizontal(|ui| {
            theme::spinner(ui, 16.0, palette.accent);
            theme::text(
                ui,
                crate::i18n::gettext(locale, "Downloading the pack…"),
                theme::regular(theme::TEXT_CONTROL),
                palette.secondary,
            );
        });
        cancel_row(app, ui);
        return;
    };
    title(ui, app, &pack.name);
    if !publisher.trim().is_empty() {
        theme::text(
            ui,
            &publisher,
            theme::regular(theme::TEXT_CONTROL),
            palette.secondary,
        );
    }
    egui::ScrollArea::vertical()
        .max_height(320.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            super::picker::sticker_preview_grid(ui, &palette, &pack.stickers, app.window_focused);
        });
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(locale, "Add to my stickers"),
                true,
            )
            .clicked()
            {
                app.actions.push(Action::AddStickerPack);
            }
            if theme::pill_button(ui, &palette, &crate::i18n::gettext(locale, "Close"), false)
                .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

/// Height of the sticker maker's picture area.
const MAKER_VIEW: f32 = 300.0;

/// Crops a chosen picture into a sticker: drag the square to move it, use the
/// slider to size it, and tag it with emojis before adding or sending it.
fn sticker_maker(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    let locale = app.locale;
    title(ui, app, &crate::i18n::gettext(locale, "Make a sticker"));
    let Some(mut draft) = app.sticker_draft.clone() else {
        cancel_row(app, ui);
        return;
    };
    let (area, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), MAKER_VIEW), Sense::drag());
    let scale = (area.width() / draft.width as f32).min(area.height() / draft.height as f32);
    let picture = egui::Rect::from_center_size(
        area.center(),
        vec2(draft.width as f32 * scale, draft.height as f32 * scale),
    );
    if response.dragged() && scale > 0.0 {
        let delta = response.drag_delta() / scale;
        draft.crop = draft.crop.moved(
            delta.x.round() as i64,
            delta.y.round() as i64,
            draft.width,
            draft.height,
        );
    }
    if ui.is_rect_visible(area) {
        ui.painter()
            .rect_filled(area, CornerRadius::same(theme::RADIUS), palette.surface);
        super::widgets::file_image(ui, &draft.source)
            .fit_to_exact_size(picture.size())
            .paint_at(ui, picture);
        let crop = egui::Rect::from_min_size(
            picture.min + vec2(draft.crop.x as f32, draft.crop.y as f32) * scale,
            egui::Vec2::splat(draft.crop.side as f32 * scale),
        );
        // Dim what the sticker leaves out.
        let shade = palette.shadow.gamma_multiply(1.6);
        for outside in [
            egui::Rect::from_min_max(picture.min, pos2(picture.max.x, crop.min.y)),
            egui::Rect::from_min_max(pos2(picture.min.x, crop.max.y), picture.max),
            egui::Rect::from_min_max(
                pos2(picture.min.x, crop.min.y),
                pos2(crop.min.x, crop.max.y),
            ),
            egui::Rect::from_min_max(
                pos2(crop.max.x, crop.min.y),
                pos2(picture.max.x, crop.max.y),
            ),
        ] {
            if outside.is_positive() {
                ui.painter().rect_filled(outside, 0.0, shade);
            }
        }
        ui.painter().rect_stroke(
            crop,
            0.0,
            Stroke::new(2.0, egui::Color32::WHITE),
            egui::StrokeKind::Inside,
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::Grab);
    let _ = response;
    let largest = draft.width.min(draft.height).max(1);
    let smallest = (largest / 8).max(1);
    let mut side = draft.crop.side;
    ui.horizontal(|ui| {
        theme::text(
            ui,
            crate::i18n::gettext(locale, "Size"),
            theme::regular(theme::TEXT_CONTROL),
            palette.secondary,
        );
        let width = ui.available_width() - 8.0;
        let mut size = side as f32;
        if super::widgets::glass_slider(
            ui,
            &palette,
            &mut size,
            smallest as f32..=largest as f32,
            width,
        )
        .changed()
        {
            side = size.round() as u32;
        }
    });
    if side != draft.crop.side {
        draft.crop = draft.crop.resized(side, draft.width, draft.height);
    }
    if draft.transparent {
        ui.horizontal(|ui| {
            super::widgets::switch(ui, &palette, &mut draft.keep_transparent);
            theme::text(
                ui,
                crate::i18n::gettext(locale, "Keep the transparent background"),
                theme::regular(theme::TEXT_CONTROL),
                palette.text,
            );
        });
    }
    let describe = crate::i18n::gettext(locale, "Emojis that describe it, like 😂 or ❤️");
    controls::Field::new(&mut draft.emojis)
        .id(egui::Id::new("sticker-maker-emojis"))
        .hint(&describe)
        .width(f32::INFINITY)
        .show(ui, &palette);
    app.sticker_draft = Some(draft);
    ui.add_space(8.0);
    let can_send = app.open_chat.is_some();
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if can_send
                && theme::pill_button(ui, &palette, &crate::i18n::gettext(locale, "Send"), true)
                    .clicked()
            {
                app.actions.push(Action::MakeSticker { send: true });
            }
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(locale, "Add to favorites"),
                !can_send,
            )
            .clicked()
            {
                app.actions.push(Action::MakeSticker { send: false });
            }
            if theme::pill_button(ui, &palette, &crate::i18n::gettext(locale, "Cancel"), false)
                .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

fn confirm_start_over(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Start over?"),
        &[
            &crate::i18n::gettext(
                locale,
                "Zeus keeps your unreadable archive as a separate file, creates a new one, and asks you to link again. Linking again brings back recent history from your phone. Afterwards, remove the old Zeus entry under Linked devices on your phone.",
            ),
            &crate::i18n::gettext(
                locale,
                "If you can restore the original keyring instead, choose Cancel and Try again: nothing is lost that way.",
            ),
        ],
        &crate::i18n::gettext(locale, "Start over"),
        [Action::StartOverArchive],
    );
}

/// Formats localized deletion guidance for direct or selected messages and the chosen scope.
fn deletion_body(locale: crate::i18n::Locale, for_everyone: bool, count: Option<usize>) -> String {
    match (for_everyone, count) {
        (false, None) => crate::i18n::gettext(locale, "This removes the message from your phone and linked devices. Other people keep their copy. Connect to WhatsApp to delete it. This cannot be undone.").into_owned(),
        (true, None) => crate::i18n::gettext(locale, "Everyone in this chat will see \"This message was deleted\" instead. It cannot be undone.").into_owned(),
        (false, Some(_)) => crate::i18n::gettext(locale, "This removes these messages from your phone and linked devices. Other people keep their copy. Connect to WhatsApp to delete them. This cannot be undone.").into_owned(),
        (true, Some(count)) => crate::i18n::ngettext(locale, "Everyone in this chat will see \"This message was deleted\" in place of the selected message. This cannot be undone.", "Everyone in this chat will see \"This message was deleted\" in place of the selected messages. This cannot be undone.", count as u32).into_owned(),
    }
}

/// Confirms deleting one message. Enter is deliberately not bound here: a
/// stray keypress must not destroy a message.
fn confirm_delete_message(
    app: &mut App,
    ui: &mut egui::Ui,
    chat: &str,
    id: &str,
    for_everyone: bool,
) {
    confirm_delete_messages(app, ui, chat, &[id.to_owned()], for_everyone, false);
}

/// Confirms deleting messages, one or the whole selection, and queues one
/// deletion per message in the chosen scope. A confirmed selection ends.
fn confirm_delete_messages(
    app: &mut App,
    ui: &mut egui::Ui,
    chat: &str,
    ids: &[String],
    for_everyone: bool,
    selection: bool,
) {
    let locale = app.locale;
    let heading = if for_everyone {
        crate::i18n::gettext(locale, "Delete for everyone?")
    } else {
        crate::i18n::gettext(locale, "Delete for me?")
    };
    let body = deletion_body(locale, for_everyone, selection.then_some(ids.len()));
    let count = selected_message_count(locale, ids.len());
    let paragraphs: Vec<&str> = if selection && !ids.is_empty() {
        vec![&count, &body]
    } else {
        vec![&body]
    };
    let mut actions: Vec<Action> = ids
        .iter()
        .map(|id| {
            let (chat, id) = (chat.to_owned(), id.clone());
            if for_everyone {
                Action::DeleteForEveryone { chat, id }
            } else {
                Action::DeleteForMe { chat, id }
            }
        })
        .collect();
    if selection {
        actions.push(Action::CancelSelection);
    }
    confirm_destructive(
        app,
        ui,
        &heading,
        &paragraphs,
        &crate::i18n::gettext(locale, "Delete"),
        actions,
    );
}

fn confirm_remove_sticker_pack(
    app: &mut App,
    ui: &mut egui::Ui,
    name: &str,
    dir: std::path::PathBuf,
) {
    let locale = app.locale;
    let body = crate::i18n::gettext(
        locale,
        "This deletes \"{name}\" and its stickers from this computer. To use it again, import it again.",
    )
    .replace("{name}", name);
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Remove sticker pack?"),
        &[&body],
        &crate::i18n::gettext(locale, "Remove"),
        [Action::DeleteStickerPack(dir)],
    );
}

fn confirm_unlink(app: &mut App, ui: &mut egui::Ui) {
    let locale = app.locale;
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Unlink this computer?"),
        &[&crate::i18n::gettext(
            locale,
            "This removes the device from WhatsApp and deletes the chats stored here. You can link again with a new code.",
        )],
        &crate::i18n::gettext(locale, "Unlink"),
        [Action::Unlink],
    );
}

fn confirm_clear_media(app: &mut App, ui: &mut egui::Ui, id: crate::model::AccountId) {
    let locale = app.locale;
    let account = app
        .accounts
        .iter()
        .find(|account| account.id == id)
        .map(|account| account.display_label(locale))
        .unwrap_or_default();
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Clear the media cache?"),
        &[
            &crate::i18n::gettext(
                locale,
                "This deletes the photos, videos, stickers and files {account} downloaded to this computer. Messages stay, and attachments download again when you open them, while WhatsApp still has them.",
            )
            .replace("{account}", &account),
            &crate::i18n::gettext(
                locale,
                "Files in a download folder you chose are kept.",
            ),
        ],
        &crate::i18n::gettext(locale, "Clear"),
        [Action::ClearMediaCache(id)],
    );
}

fn confirm_remove(app: &mut App, ui: &mut egui::Ui, id: crate::model::AccountId) {
    let locale = app.locale;
    confirm_destructive(
        app,
        ui,
        &crate::i18n::gettext(locale, "Remove this account?"),
        &[&crate::i18n::gettext(
            locale,
            "This unlinks the number on this computer and deletes its local chats. Other accounts stay.",
        )],
        &crate::i18n::gettext(locale, "Remove"),
        [Action::RemoveAccount(id)],
    );
}

/// A confirmation for something that cannot be undone: the question, what it
/// destroys (the first paragraph in the text colour, any after it as a smaller
/// note), then Cancel and a red button that queues `action` and closes the
/// dialog. Callers pass translated text. Enter is deliberately not bound: a
/// stray keypress must not destroy anything.
pub(super) fn confirm_destructive(
    app: &mut App,
    ui: &mut egui::Ui,
    heading: &str,
    body: &[&str],
    button: &str,
    actions: impl IntoIterator<Item = Action>,
) {
    let palette = app.palette;
    title(ui, app, heading);
    for (index, paragraph) in body.iter().enumerate() {
        let (font, colour) = if index == 0 {
            (theme::regular(theme::TEXT_BODY), palette.text)
        } else {
            (theme::regular(theme::TEXT_CONTROL), palette.secondary)
        };
        theme::paragraph(ui, *paragraph, font, colour);
    }
    ui.add_space(8.0);
    let cancel = crate::i18n::gettext(app.locale, "Cancel");
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if danger_button(ui, app, button).clicked() {
                app.actions.extend(actions);
                app.actions.push(Action::CloseDialog);
            }
            if theme::pill_button(ui, &palette, &cancel, false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

/// Asks before revoking a group's invite link: everyone holding the old
/// one loses the way in.
fn confirm_reset_invite_link(app: &mut App, ui: &mut egui::Ui, chat: &str) {
    let palette = app.palette;
    let locale = app.locale;
    title(
        ui,
        app,
        crate::i18n::gettext(locale, "Reset the invite link?").as_ref(),
    );
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            locale,
            "The current link will stop working, and nobody can join with it any more. A new link replaces it.",
        ),
        theme::regular(theme::TEXT_BODY),
        palette.text,
    );
    ui.add_space(8.0);
    confirm_buttons(
        app,
        ui,
        crate::i18n::gettext(locale, "Reset link").as_ref(),
        Action::ResetInviteLink(chat.to_owned()),
    );
}

/// What a call says while a proxy is set, before it is placed, before a
/// call link is joined, and while it rings. The literal stays inside
/// `gettext` so the catalogs pick it up.
pub(crate) fn proxy_skipped_by_calls(locale: crate::i18n::Locale) -> String {
    crate::i18n::gettext(
        locale,
        "Calls don't use your proxy. WhatsApp's call servers will see this computer's address.",
    )
    .into_owned()
}

/// Asks before a call while a proxy is set: the call's audio and video go
/// around it, straight to WhatsApp's call servers.
fn confirm_call_without_proxy(
    app: &mut App,
    ui: &mut egui::Ui,
    chat: crate::model::ChatId,
    video: bool,
    proxy: crate::proxy::CallProxyKey,
) {
    let palette = app.palette;
    let locale = app.locale;
    title(
        ui,
        app,
        crate::i18n::gettext(locale, "Call without the proxy?").as_ref(),
    );
    theme::paragraph(
        ui,
        proxy_skipped_by_calls(locale),
        theme::regular(13.5),
        palette.text,
    );
    ui.add_space(10.0);
    confirm_buttons(
        app,
        ui,
        crate::i18n::gettext(locale, "Call anyway").as_ref(),
        Action::CallWithoutProxy { chat, video, proxy },
    );
}

/// Asks before joining a call link: the message, button or preview that
/// held it may have said anything, and joining turns on the microphone.
/// While a proxy is set it says the call goes around it too, so a link
/// asks once.
fn confirm_join_call_link(
    app: &mut App,
    ui: &mut egui::Ui,
    token: String,
    video: bool,
    proxy: Option<crate::proxy::CallProxyKey>,
) {
    let palette = app.palette;
    let locale = app.locale;
    title(
        ui,
        app,
        crate::i18n::gettext(locale, "Join the call?").as_ref(),
    );
    let said = if video {
        crate::i18n::gettext(
            locale,
            "This link joins a video call. Your microphone and camera turn on as you join.",
        )
    } else {
        crate::i18n::gettext(
            locale,
            "This link joins a voice call. Your microphone turns on as you join.",
        )
    };
    theme::paragraph(ui, said, theme::regular(13.5), palette.text);
    if proxy.is_some() {
        ui.add_space(4.0);
        theme::paragraph(
            ui,
            proxy_skipped_by_calls(locale),
            theme::regular(13.5),
            palette.text,
        );
    }
    ui.add_space(10.0);
    confirm_buttons(
        app,
        ui,
        crate::i18n::gettext(locale, "Join").as_ref(),
        Action::JoinCallLink {
            token,
            video,
            proxy,
        },
    );
}

/// Asks before removing someone from a group.
fn confirm_remove_member(app: &mut App, ui: &mut egui::Ui, chat: &str, member: &str) {
    let palette = app.palette;
    let locale = app.locale;
    let name = app.display_name(member);
    let group = app
        .chat(chat)
        .map(|chat| app.chat_title(chat))
        .unwrap_or_default();
    title(
        ui,
        app,
        crate::i18n::gettext(locale, "Remove from the group?").as_ref(),
    );
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            locale,
            "{name} will no longer receive messages from {group}. You can add them again later.",
        )
        .replace("{name}", &name)
        .replace("{group}", &group),
        theme::regular(theme::TEXT_BODY),
        palette.text,
    );
    ui.add_space(8.0);
    confirm_buttons(
        app,
        ui,
        crate::i18n::gettext(locale, "Remove").as_ref(),
        Action::ChangeGroupMember {
            chat: chat.to_owned(),
            member: member.to_owned(),
            change: crate::group_admin::MemberChange::Remove,
        },
    );
}

/// A destructive button and Cancel, at the right.
fn confirm_buttons(app: &mut App, ui: &mut egui::Ui, label: &str, action: Action) {
    let palette = app.palette;
    let cancel = crate::i18n::gettext(app.locale, "Cancel");
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if danger_button(ui, app, label).clicked() {
                app.actions.push(action);
            }
            if theme::pill_button(ui, &palette, cancel.as_ref(), false).clicked() {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

fn confirm_leave_group(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let palette = app.palette;
    let chat = app.chat(id);
    let archived = chat.is_some_and(|chat| chat.archived);
    let channel = chat.is_some_and(crate::model::Chat::is_channel);
    let locale = app.locale;
    let question = if channel {
        crate::i18n::gettext(locale, "Leave this channel?")
    } else {
        crate::i18n::gettext(locale, "Leave this group?")
    };
    title(ui, app, question.as_ref());
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            locale,
            "You will not receive new messages. The local history stays on this computer.",
        ),
        theme::regular(theme::TEXT_BODY),
        palette.text,
    );
    ui.add_space(8.0);
    let leave_label = if channel {
        crate::i18n::gettext(locale, "Leave channel")
    } else {
        crate::i18n::gettext(locale, "Leave group")
    };
    if danger_button(ui, app, leave_label.as_ref()).clicked() {
        app.actions.push(Action::LeaveGroup {
            chat: id.to_owned(),
            archive: false,
        });
    }
    if !archived {
        ui.add_space(crate::theme::SPACE_XS);
        let archive_label = if channel {
            crate::i18n::gettext(locale, "Leave channel and archive")
        } else {
            crate::i18n::gettext(locale, "Leave group and archive")
        };
        if theme::pill_button(ui, &palette, archive_label.as_ref(), false).clicked() {
            app.actions.push(Action::LeaveGroup {
                chat: id.to_owned(),
                archive: true,
            });
        }
    }
    ui.add_space(crate::theme::SPACE_S);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if theme::pill_button(
                ui,
                &palette,
                crate::i18n::gettext(locale, "Cancel").as_ref(),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

fn pair_with_phone(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    title(
        ui,
        app,
        &crate::i18n::gettext(app.locale, "Link with a phone number"),
    );
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            app.locale,
            "Enter the WhatsApp phone number with its country code. Do not include a plus sign or leading zero. You will get a code to enter on the phone.",
        ),
        theme::regular(theme::TEXT_CONTROL),
        palette.secondary,
    );
    ui.add_space(crate::theme::SPACE_XS);
    let id = egui::Id::new("pair-phone");
    let submit = ui.memory(|memory| memory.has_focus(id))
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    let field = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                // Set the row height from the field instead of the shorter label.
                ui.set_min_height(
                    ui.ctx()
                        .fonts_mut(|fonts| fonts.row_height(&theme::regular(theme::TEXT_SECTION)))
                        + 4.0,
                );
                theme::text(
                    ui,
                    "+",
                    theme::semibold(theme::TEXT_SECTION),
                    palette.secondary,
                );
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.pair_phone)
                        .id(id)
                        .hint_text(
                            egui::RichText::new("15551234567")
                                .color(palette.dim)
                                .font(theme::regular(theme::TEXT_SECTION)),
                        )
                        .font(theme::regular(theme::TEXT_SECTION))
                        .text_color(palette.text)
                        .frame(egui::Frame::NONE)
                        .desired_width(f32::INFINITY),
                );
                if !response.has_focus() && app.pair_phone.is_empty() {
                    response.request_focus();
                }
            });
        });
    theme::focus_outline(ui, id, field.response.rect, f32::from(theme::RADIUS));
    ui.add_space(crate::theme::SPACE_S);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let ready = app.pair_phone.chars().filter(char::is_ascii_digit).count() >= 7;
            // Stay the main action, but look and read as unavailable until
            // the number is long enough.
            let hint = crate::i18n::gettext(
                app.locale,
                "Enter the whole number, starting with the country code",
            );
            let get_code = ui
                .add_enabled_ui(ready, |ui| {
                    theme::pill_button(
                        ui,
                        &palette,
                        &crate::i18n::gettext(app.locale, "Get a code"),
                        true,
                    )
                    .on_disabled_hover_text(hint)
                })
                .inner;
            if (get_code.clicked() || submit) && ready {
                app.actions
                    .push(Action::PairWithPhone(app.pair_phone.clone()));
            }
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(app.locale, "Cancel"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
        });
    });
}

fn new_contact(app: &mut App, ui: &mut egui::Ui) {
    let palette = app.palette;
    title(ui, app, &crate::i18n::gettext(app.locale, "New contact"));
    theme::paragraph(
        ui,
        crate::i18n::gettext(
            app.locale,
            "Enter a phone number with its country code. Add a name to save the contact, or leave it blank to message the number without saving it. WhatsApp uses the first name as the display name.",
        ),
        theme::regular(theme::TEXT_CONTROL),
        palette.secondary,
    );
    ui.add_space(crate::theme::SPACE_XS);
    let boxed = |ui: &mut egui::Ui, inner: &mut dyn FnMut(&mut egui::Ui) -> egui::Response| {
        let field = Frame::new()
            .fill(palette.surface)
            .corner_radius(CornerRadius::same(theme::RADIUS))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(
                        ui.ctx().fonts_mut(|fonts| {
                            fonts.row_height(&theme::regular(theme::TEXT_SECTION))
                        }) + 4.0,
                    );
                    inner(ui)
                })
                .inner
            });
        theme::focus_outline(
            ui,
            field.inner.id,
            field.response.rect,
            f32::from(theme::RADIUS),
        );
        field.inner
    };
    macro_rules! edit {
        ($buffer:expr, $salt:literal, $hint:expr, $width:expr) => {
            egui::TextEdit::singleline($buffer)
                .id(egui::Id::new($salt))
                .hint_text(
                    egui::RichText::new($hint)
                        .color(palette.dim)
                        .font(theme::regular(theme::TEXT_SECTION)),
                )
                .font(theme::regular(theme::TEXT_SECTION))
                .text_color(palette.text)
                .frame(egui::Frame::NONE)
                .desired_width($width)
        };
    }
    let phone_empty = app.new_contact_phone.is_empty();
    let phone_field = boxed(ui, &mut |ui| {
        let response = ui.add(edit!(
            &mut app.new_contact_phone,
            "new-contact-phone",
            "+1 555 123 4567",
            f32::INFINITY
        ));
        if !response.has_focus() && phone_empty {
            response.request_focus();
        }
        response
    });
    ui.add_space(crate::theme::SPACE_XS);
    let first_name_hint = crate::i18n::gettext(app.locale, "First name");
    let surname_hint = crate::i18n::gettext(app.locale, "Surname");
    let (first_field, last_field) = ui
        .horizontal(|ui| {
            let half = (ui.available_width() - ui.spacing().item_spacing.x) / 2.0 - 24.0;
            let format =
                egui::TextFormat::simple(theme::regular(theme::TEXT_SECTION), palette.text);
            let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _: f32| {
                crate::bidi::layout_field(ui, text.as_str(), &format)
            };
            let first_align = if crate::bidi::base_rtl(&app.new_contact_name) {
                Align::RIGHT
            } else {
                Align::LEFT
            };
            let last_align = if crate::bidi::base_rtl(&app.new_contact_last) {
                Align::RIGHT
            } else {
                Align::LEFT
            };
            let first = boxed(ui, &mut |ui| {
                ui.add(
                    edit!(
                        &mut app.new_contact_name,
                        "new-contact-first",
                        first_name_hint.as_ref(),
                        half
                    )
                    .horizontal_align(first_align)
                    .layouter(&mut layouter),
                )
            });
            let last = boxed(ui, &mut |ui| {
                ui.add(
                    edit!(
                        &mut app.new_contact_last,
                        "new-contact-last",
                        surname_hint.as_ref(),
                        half
                    )
                    .horizontal_align(last_align)
                    .layouter(&mut layouter),
                )
            });
            (first, last)
        })
        .inner;
    // A leading plus, spaces, hyphens and brackets are formatting; anything
    // else (an extension, a letter) would change the number, so it is refused.
    let digits = crate::util::international_phone(&app.new_contact_phone).unwrap_or_default();
    let ready = !digits.is_empty() && !app.new_contact_pending;
    let named = !app.new_contact_name.trim().is_empty() || !app.new_contact_last.trim().is_empty();
    let submitted =
        (phone_field.lost_focus() || first_field.lost_focus() || last_field.lost_focus())
            && ui.input(|input| input.key_pressed(egui::Key::Enter));
    ui.add_space(crate::theme::SPACE_XS);
    // As on the phone, each contact chooses; the choice starts the next one.
    ui.add_enabled(
        named,
        egui::Checkbox::new(
            &mut app.new_contact_to_phone,
            crate::i18n::gettext(app.locale, "Also save to your phone's contacts"),
        ),
    );
    let to_phone = Some(app.new_contact_to_phone);
    ui.add_space(crate::theme::SPACE_S);
    ui.horizontal(|ui| {
        if app.new_contact_pending {
            theme::spinner(ui, 16.0, palette.accent);
            theme::text(
                ui,
                crate::i18n::gettext(app.locale, "Checking the number…"),
                theme::regular(theme::TEXT_CAPTION),
                palette.secondary,
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (save, message) = ui
                .add_enabled_ui(ready, |ui| {
                    let hint = if app.new_contact_pending {
                        crate::i18n::gettext(app.locale, "Checking the number…")
                    } else {
                        crate::i18n::gettext(
                            app.locale,
                            "Enter a phone number with its country code, using only digits, spaces, hyphens and brackets",
                        )
                    };
                    let save = theme::pill_button(
                        ui,
                        &palette,
                        &crate::i18n::gettext(app.locale, "Save contact"),
                        named,
                    )
                    .on_disabled_hover_text(hint.as_ref())
                    .clicked();
                    let message = theme::pill_button(
                        ui,
                        &palette,
                        &crate::i18n::gettext(app.locale, "Message"),
                        !named,
                    )
                    .on_disabled_hover_text(hint.as_ref())
                    .clicked();
                    (save, message)
                })
                .inner;
            if theme::pill_button(
                ui,
                &palette,
                &crate::i18n::gettext(app.locale, "Cancel"),
                false,
            )
            .clicked()
            {
                app.actions.push(Action::CloseDialog);
            }
            // Enter saves a named contact or opens an unnamed chat.
            if ready && (save || (submitted && named)) {
                app.actions.push(Action::NewContact {
                    phone: digits.clone(),
                    first: app.new_contact_name.trim().to_owned(),
                    last: app.new_contact_last.trim().to_owned(),
                    to_phone,
                });
            } else if ready && (message || submitted) {
                app.actions.push(Action::NewContact {
                    phone: digits.clone(),
                    first: String::new(),
                    last: String::new(),
                    to_phone: None,
                });
            }
        });
    });
}

/// The disappearing-message timer line, centred under a chat's photo with the
/// same timer icon as the chat list badge, and what it drew.
///
/// The row is measured and centred by hand: a nested centred container claims
/// the column's whole height in egui. The text is cut to what is left beside
/// the icon, so a long translation cannot widen the dialog, and the horizontal
/// item spacing is cleared because egui adds it on top of `gap`, which would
/// otherwise make the row wider than the budget it was measured against.
pub(super) fn disappearing_timer_row(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    text: &str,
) -> TimerRow {
    const ICON: f32 = 12.0;
    const GAP: f32 = 5.0;
    let font = theme::regular(theme::TEXT_CAPTION);
    let line = super::widgets::line(
        ui,
        text,
        font,
        palette.secondary,
        (ui.available_width() - ICON - GAP).max(0.0),
        1,
    );
    let height = line.size().y;
    let mut drawn = TimerRow {
        text: text.to_owned(),
        rect: Rect::NOTHING,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(((ui.available_width() - ICON - GAP - line.size().x) / 2.0).max(0.0));
        let (slot, _) = ui.allocate_exact_size(vec2(ICON, height), Sense::hover());
        let icon = Rect::from_center_size(slot.center(), vec2(ICON, ICON));
        theme::paint_icon(ui, Icon::Timer, icon, ICON, palette.secondary);
        ui.add_space(GAP);
        let (slot, _) = ui.allocate_exact_size(line.size(), Sense::hover());
        line.paint(ui, slot.min, palette.secondary);
        drawn.rect = icon.union(slot);
    });
    drawn
}

/// Where the disappearing-message timer row was drawn, for tests: what it
/// said and where it landed, and nothing at all when no row was drawn.
pub fn disappearing_timer_id() -> egui::Id {
    egui::Id::new("disappearing-timer")
}

/// The timer row as drawn, for tests.
#[derive(Clone, Debug)]
pub struct TimerRow {
    pub text: String,
    pub rect: egui::Rect,
}

/// A filled button for a destructive action.
pub(super) fn danger_button(ui: &mut egui::Ui, app: &mut App, label: &str) -> egui::Response {
    let palette = app.palette;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        theme::semibold(theme::TEXT_CONTROL),
        egui::Color32::WHITE,
    );
    let size = galley.size() + egui::vec2(36.0, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    // Announced like every other button: AccessKit reads its label. In a
    // dialog egui's own Tab order reaches it; in the info panel the caller
    // puts it in the main cycle.
    theme::reveal_focus(&response);
    theme::focus_outline(ui, response.id, rect, rect.height() / 2.0);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), label)
    });
    if ui.is_rect_visible(rect) {
        let hover = super::chats::row_hover_amount(ui, response.id, response.hovered());
        let fill = palette.danger.gamma_multiply(1.0 - 0.15 * hover);
        ui.painter().rect_filled(rect, rect.height() / 2.0, fill);
        ui.painter().galley(
            rect.center() - galley.size() / 2.0,
            galley,
            egui::Color32::WHITE,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    /// An app over a temporary home the caller keeps alive for the test.
    fn forward_app() -> (tempfile::TempDir, crate::app::App) {
        let root = tempfile::tempdir().unwrap();
        let app = crate::app::App::headless(
            crate::paths::AppDirs::under(root.path()),
            crate::settings::Settings::default(),
        )
        .0;
        (root, app)
    }

    #[test]
    fn forward_search_reuses_unsaved_phone_titles() {
        let (_root, app) = forward_app();
        let chat = crate::model::Chat::new("5511999990000@s.whatsapp.net".into(), String::new());
        // An empty query matches without building the title.
        assert!(super::forward_matches(&app, &chat, "", ""));
        assert!(app.forward_titles.borrow().is_empty());
        // The first search builds the title once and keeps it.
        let title = super::forward_title(&app, &chat);
        assert!(!super::forward_matches(&app, &chat, &title, "alice"));
        assert_eq!(app.forward_titles.borrow()[&chat.id], app.chat_title(&chat));
        // The number alone still finds the chat.
        assert!(super::forward_matches(&app, &chat, &title, "5511"));
    }

    /// Frame cost of the forward dialog over an account the size of a busy
    /// phone: `cargo test --release forward_dialog_frame_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn forward_dialog_frame_cost() {
        use crate::model::{Chat, Dialog};
        let (_root, mut app) = forward_app();
        let named = 1500;
        for index in 0..named {
            let mut chat = Chat::new(
                format!("5527{index:09}@s.whatsapp.net"),
                format!("Contato Simões {index}"),
            );
            chat.last_activity = index;
            app.chats.push(chat);
        }
        // The two newest named chats, the rows the warm phase hovers and
        // selects between.
        let row_ids = [named - 1, named - 2].map(|index| format!("5527{index:09}@s.whatsapp.net"));
        // More unsaved numbers than util::phone can cache.
        for index in 0..5000 {
            app.chats.push(Chat::new(
                format!("55119{index:08}@s.whatsapp.net"),
                String::new(),
            ));
        }
        for index in 0..500 {
            let name = if index % 5 == 0 {
                String::new()
            } else {
                format!("Grupo 🚗 {index}")
            };
            let mut chat = Chat::new(format!("1203630{index:09}@g.us"), name);
            chat.participants = (0..256)
                .map(|member| format!("5511{:09}@s.whatsapp.net", index * 1000 + member))
                .collect();
            chat.last_activity = 2000 + index;
            app.chats.push(chat);
        }
        app.dialog = Some(Dialog::Forward {
            chat: "source".into(),
            messages: vec!["m".into()],
        });
        let ctx = egui::Context::default();
        for search in ["", "sim", "simo"] {
            app.forward_search = search.into();
            let mut times = Vec::new();
            while times.len() < 30 {
                // The warm search phase hovers the drawn rows and keeps one of
                // them selected every few frames, as a reader picking
                // recipients does.
                let mut events = Vec::new();
                if search == "simo" {
                    let id = &row_ids[times.len() % row_ids.len()];
                    let rect = ctx
                        .data(|data| {
                            data.get_temp::<egui::Rect>(egui::Id::new(("forward-recipient", id)))
                        })
                        .expect("the hovered forward row is drawn");
                    events.push(egui::Event::PointerMoved(rect.center()));
                    if times.len() % 4 == 0 {
                        if times.len() % 8 == 0 {
                            app.forward_recipients.clear();
                        } else {
                            app.forward_recipients.push(row_ids[0].clone());
                        }
                    }
                }
                let start = std::time::Instant::now();
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1400.0, 900.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| super::show(&mut app, ui.ctx()),
                );
                output.textures_delta.clear();
                times.push(start.elapsed());
            }
            let first = times[0];
            times.sort();
            println!(
                "forward frame search={search:?} first={first:?} median={:?} min={:?} max={:?} ({} frames), {} cached titles",
                times[times.len() / 2],
                times[0],
                times.last().unwrap(),
                times.len(),
                app.forward_titles.borrow().len()
            );
        }
    }

    #[test]
    fn forward_search_ignores_case_and_accents() {
        let (_root, app) = forward_app();
        let debora = crate::model::Chat::new("1@g.us".into(), "Débora".into());
        let decomposed = crate::model::Chat::new("2@g.us".into(), "De\u{301}bora".into());
        let ada = crate::model::Chat::new("5511999990000@s.whatsapp.net".into(), "Ada".into());
        for query in ["debora", "DÉB", "De\u{301}bora"] {
            let needle = crate::util::search_key(query);
            assert!(
                super::forward_matches(&app, &debora, &debora.name, &needle),
                "{query}"
            );
            assert!(
                super::forward_matches(&app, &decomposed, &decomposed.name, &needle),
                "{query}"
            );
        }
        let needle = crate::util::search_key("5511");
        assert!(super::forward_matches(&app, &ada, &ada.name, &needle));
        assert!(!super::forward_matches(
            &app,
            &ada,
            &ada.name,
            &crate::util::search_key("bob")
        ));
    }

    #[test]
    fn contact_choices_list_named_chats_and_contacts_once_without_locked_ones() {
        let (_directory, mut app) = forward_app();
        app.me = Some("490000000000@s.whatsapp.net".into());
        let ada = "491700000001@s.whatsapp.net";
        app.contacts.insert(
            ada.into(),
            crate::model::Contact {
                id: ada.into(),
                full_name: Some("Débora".into()),
                ..Default::default()
            },
        );
        let chat = "491700000003@s.whatsapp.net";
        app.chats.push(Chat::new(chat.into(), "Chat Name".into()));
        let mut locked = Chat::new("491700000002@s.whatsapp.net".into(), "Locked".into());
        locked.locked = true;
        app.chats.push(locked);
        let phone = "5511999999999@s.whatsapp.net";
        app.chats.push(Chat::new(phone.into(), String::new()));

        let search = |app: &crate::app::App, query: &str| {
            super::contact_choices(app, &crate::util::search_key(query))
        };
        assert_eq!(search(&app, ""), [phone, chat, ada]);
        assert_eq!(search(&app, "chat"), [chat]);
        assert_eq!(search(&app, "debora"), [ada]);
        assert_eq!(search(&app, "55119999"), [phone]);
        let italian = "393331234567@s.whatsapp.net";
        app.contacts.insert(
            italian.into(),
            crate::model::Contact {
                id: italian.into(),
                ..Default::default()
            },
        );
        assert_eq!(search(&app, "333 123"), [italian]);
        assert_eq!(search(&app, "+39 333"), [italian]);
    }

    #[test]
    fn new_chat_choices_match_and_sort_by_their_search_key() {
        let (_root, mut app) = forward_app();
        for (number, name) in [
            ("491500000001", "Zoe"),
            ("491500000002", "émile"),
            ("491500000003", "Ada"),
            ("491500000004", "Eva"),
        ] {
            let id = format!("{number}@s.whatsapp.net");
            app.contacts.insert(
                id.clone(),
                crate::model::Contact {
                    id,
                    full_name: Some(name.into()),
                    ..Default::default()
                },
            );
        }
        let names = |needle: &str| -> Vec<String> {
            super::contact_choices(&app, &crate::util::search_key(needle))
                .into_iter()
                .filter_map(|id| app.contacts[&id].full_name.clone())
                .collect()
        };
        assert_eq!(names(""), ["Ada", "émile", "Eva", "Zoe"]);
        assert_eq!(names("E"), ["émile", "Eva", "Zoe"]);
        assert_eq!(names("EMI"), ["émile"]);
        assert_eq!(names("4915000000"), ["Ada", "émile", "Eva", "Zoe"]);
    }

    /// Frame cost of the member picker's contact list over a busy account:
    /// `cargo test --release contact_choices_frame_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark"]
    fn contact_choices_frame_cost() {
        let (_directory, mut app) = forward_app();
        for index in 0..3_000 {
            let id = format!("5527{index:09}@s.whatsapp.net");
            app.contacts.insert(
                id.clone(),
                crate::model::Contact {
                    id,
                    full_name: Some(format!("Contato Simões {index}")),
                    ..Default::default()
                },
            );
        }
        for index in 0..3_000 {
            app.chats.push(Chat::new(
                format!("55119{index:08}@s.whatsapp.net"),
                format!("Chat {index}"),
            ));
        }
        let mut times = Vec::new();
        for _ in 0..10 {
            let start = std::time::Instant::now();
            let choices = super::contact_choices(&app, "simo");
            std::hint::black_box(choices);
            times.push(start.elapsed());
        }
        eprintln!("contact choices frames: {times:?}");
    }

    #[test]
    fn chinese_delete_body_is_neutral_for_one_or_multiple_selected_messages() {
        for count in [1, 2] {
            let body =
                super::deletion_body(crate::i18n::Locale::ChineseSimplified, false, Some(count));
            assert!(body.contains("手机和关联设备"), "{body}");
            assert!(body.contains("所选消息"), "{body}");
            assert!(!body.contains("这些消息"), "{body}");
        }
    }
    use crate::model::{Chat, ChatKind};
    use crate::theme;

    /// The timer line stays inside the chat info dialog's own width whatever it
    /// has to say: a label longer than the dialog is cut, not laid out wider,
    /// and a short one is centred on it.
    #[test]
    fn the_timer_row_fits_the_dialog_however_long_its_label() {
        let width = 360.0_f32;
        for label in [
            "Disappearing messages: 24 hours",
            "Disappearing messages: 90 days",
            &"Disappearing messages: a translation far longer than any chat info dialog can be "
                .repeat(4),
        ] {
            let bounds = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, 400.0));
            let ctx = egui::Context::default();
            let slot = std::cell::RefCell::new(None);
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(bounds),
                    ..Default::default()
                },
                |ui| {
                    let mut row_ui = egui::Ui::new(
                        ui.ctx().clone(),
                        egui::Id::new("timer-row-test"),
                        egui::UiBuilder::new().max_rect(bounds),
                    );
                    *slot.borrow_mut() = Some(super::disappearing_timer_row(
                        &mut row_ui,
                        &theme::Palette::dark(),
                        label,
                    ));
                },
            );
            // Headless tests must apply font-atlas updates themselves.
            output.textures_delta.clear();
            let drawn = slot.into_inner().expect("a drawn row");
            assert!(
                drawn.rect.left() >= bounds.left() - 0.5,
                "{label:?}: {} starts left of the dialog",
                drawn.rect.left()
            );
            assert!(
                drawn.rect.right() <= bounds.right() + 0.5,
                "{label:?}: {} runs past the dialog",
                drawn.rect.right()
            );
            assert!(
                (drawn.rect.center().x - bounds.center().x).abs() < 1.0,
                "{label:?}: off centre by {}",
                drawn.rect.center().x - bounds.center().x
            );
        }
    }

    #[test]
    fn locked_chats_are_not_forward_destinations() {
        let mut chat = Chat::new("1@s.whatsapp.net".into(), "Ada".into());
        chat.locked = true;

        assert!(!super::forwardable(&chat));

        chat.locked = false;
        assert!(super::forwardable(&chat));

        chat.kind = ChatKind::Broadcast;
        assert!(!super::forwardable(&chat));
    }

    fn draw_forward(
        app: &mut crate::app::App,
        ctx: &egui::Context,
        size: egui::Vec2,
        events: Vec<egui::Event>,
    ) {
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| {
                super::show(app, ui.ctx());
            },
        );
        output.textures_delta.clear();
    }

    fn click_at(app: &mut crate::app::App, ctx: &egui::Context, size: egui::Vec2, pos: egui::Pos2) {
        draw_forward(
            app,
            ctx,
            size,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
        );
        draw_forward(
            app,
            ctx,
            size,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
        );
    }

    #[test]
    fn forward_categories_tab_lists_and_toggles_and_chats_tab_never_blocks_over_five() {
        let directory = tempfile::tempdir().unwrap();
        let (mut app, _events) = crate::app::App::headless(
            crate::paths::AppDirs::under(directory.path()),
            crate::settings::Settings::default(),
        );
        app.labels = vec![crate::model::Label {
            id: "vip".into(),
            name: "VIP".into(),
            color_hex: "#3b82f6".into(),
            created_at: 1,
        }];
        for index in 0..7 {
            let mut chat = Chat::new(format!("c{index}@s.whatsapp.net"), format!("Chat {index}"));
            chat.labels = vec!["vip".into()];
            chat.last_activity = 100 - i64::from(index);
            app.chats.push(chat);
        }
        let ctx = egui::Context::default();
        app.attach(&ctx);
        app.dialog = Some(crate::model::Dialog::Forward {
            chat: "source@s.whatsapp.net".into(),
            messages: vec!["m1".into()],
        });

        let size = egui::vec2(720.0, 760.0);
        for _ in 0..2 {
            draw_forward(&mut app, &ctx, size, Vec::new());
        }

        // Select 6 chats directly on Chats tab without blocking the 6th or 7th.
        for index in 0..6 {
            let id = format!("c{index}@s.whatsapp.net");
            let rect = ctx
                .data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("forward-recipient", &id))))
                .expect("recipient row drawn");
            click_at(&mut app, &ctx, size, rect.center());
            let expected = crate::model::Action::ToggleForwardRecipient(id);
            assert!(
                app.actions.contains(&expected),
                "row {index} must remain selectable above 5"
            );
            app.apply_actions(&ctx);
            draw_forward(&mut app, &ctx, size, Vec::new());
        }
        assert_eq!(app.forward_recipients.len(), 6);

        // Switch to Categories tab by clicking the segmented button.
        let cat_tab = ctx
            .data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("forward-tab", "categories"))))
            .expect("categories tab rect");
        click_at(&mut app, &ctx, size, cat_tab.center());
        assert_eq!(app.forward_tab, crate::model::ForwardTab::Categories);
        for _ in 0..2 {
            draw_forward(&mut app, &ctx, size, Vec::new());
        }

        for key in ["custom:vip", "favorites", "groups"] {
            assert!(
                ctx.data(|data| {
                    data.get_temp::<egui::Rect>(egui::Id::new(("forward-category", key)))
                })
                .is_some(),
                "category row {key} should be rendered"
            );
        }

        let vip_rect = ctx
            .data(|data| {
                data.get_temp::<egui::Rect>(egui::Id::new(("forward-category", "custom:vip")))
            })
            .unwrap();
        click_at(&mut app, &ctx, size, vip_rect.center());
        let expected = crate::model::Action::ToggleForwardCategory(
            crate::model::ForwardCategory::Custom("vip".into()),
        );
        assert!(app.actions.contains(&expected));
    }

    #[test]
    fn forward_dialog_fits_360x240_with_over_five_recipients_on_both_tabs() {
        for tab in [
            crate::model::ForwardTab::Chats,
            crate::model::ForwardTab::Categories,
        ] {
            let directory = tempfile::tempdir().unwrap();
            let (mut app, _events) = crate::app::App::headless(
                crate::paths::AppDirs::under(directory.path()),
                crate::settings::Settings::default(),
            );
            app.locale = crate::i18n::Locale::PortugueseBrazil;
            app.labels = vec![crate::model::Label {
                id: "vip".into(),
                name: "VIP".into(),
                color_hex: "#22c55e".into(),
                created_at: 1,
            }];
            for index in 0..7 {
                let mut chat =
                    Chat::new(format!("c{index}@s.whatsapp.net"), format!("Chat {index}"));
                let id = chat.id.clone();
                chat.labels = vec!["vip".into()];
                chat.favorite = true;
                chat.last_activity = 100 - i64::from(index);
                app.chats.push(chat);
                app.forward_recipients.push(id);
            }
            app.forward_tab = tab;
            app.dialog = Some(crate::model::Dialog::Forward {
                chat: "source@s.whatsapp.net".into(),
                messages: vec!["m1".into()],
            });

            let ctx = egui::Context::default();
            app.attach(&ctx);
            let size = egui::vec2(360.0, 240.0);
            for _ in 0..3 {
                draw_forward(&mut app, &ctx, size, Vec::new());
            }
            let viewport = ctx.content_rect();
            for part in ["modal", "footer", "list", "close"] {
                let rect = ctx
                    .data(|data| {
                        data.get_temp::<egui::Rect>(egui::Id::new(("forward-layout", part)))
                    })
                    .expect(part);
                assert!(
                    rect.is_positive() && viewport.expand(1.0).contains_rect(rect),
                    "{tab:?} {part}: {rect:?} outside {viewport:?}"
                );
            }
            let list = ctx
                .data(|data| data.get_temp::<egui::Rect>(egui::Id::new(("forward-layout", "list"))))
                .unwrap();
            let footer = ctx
                .data(|data| {
                    data.get_temp::<egui::Rect>(egui::Id::new(("forward-layout", "footer")))
                })
                .unwrap();
            assert!(
                list.bottom() <= footer.top() + 1.0,
                "{tab:?}: list overlaps footer ({list:?} vs {footer:?})"
            );
            assert!(list.height() >= 16.0, "{tab:?}: list collapsed ({list:?})");
        }
    }

    #[test]
    fn about_dialog_renders_fork_version_links_and_attribution() {
        use crate::model::Action;

        fn collect_texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Vec(shapes) => {
                    shapes.iter().for_each(|shape| collect_texts(shape, out));
                }
                egui::Shape::Text(text) => {
                    out.push((
                        text.galley.text().to_owned(),
                        egui::Rect::from_min_size(text.pos, text.galley.size()),
                    ));
                }
                _ => {}
            }
        }

        assert_eq!(env!("CARGO_PKG_VERSION"), "1.2.2");
        assert_eq!(
            env!("CARGO_PKG_REPOSITORY"),
            "https://github.com/ctnkyaumt/Zeus"
        );

        let directory = tempfile::tempdir().unwrap();
        let (mut app, _events) = crate::app::App::headless(
            crate::paths::AppDirs::under(directory.path()),
            crate::settings::Settings::default(),
        );
        app.dialog = Some(crate::model::Dialog::About);
        let ctx = egui::Context::default();
        app.attach(&ctx);
        let size = egui::vec2(720.0, 760.0);

        let mut texts = Vec::new();
        for _ in 0..2 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| {
                    super::show(&mut app, ui.ctx());
                },
            );
            output.textures_delta.clear();
            texts.clear();
            for clipped in &output.shapes {
                collect_texts(&clipped.shape, &mut texts);
            }
        }

        let joined: String = texts
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        for expected in [
            "Version 1.2.2",
            "Windows-focused native WhatsApp client",
            "Source code",
            "Releases",
            "whatsapp-rust",
            "ctnkyaumt",
            "Zeus",
            "Keshav",
            "ZapFast",
            "Carmine Paolino",
        ] {
            assert!(
                joined.contains(expected),
                "missing {expected:?} in:\n{joined}"
            );
        }

        let source_pos = texts
            .iter()
            .find(|(text, _)| text == "Source code")
            .unwrap()
            .1
            .center();
        click_at(&mut app, &ctx, size, source_pos);
        let open_source = Action::OpenUrl("https://github.com/ctnkyaumt/Zeus".to_owned());
        assert!(app.actions.contains(&open_source));
        app.actions.clear();

        let releases_pos = texts
            .iter()
            .find(|(text, _)| text == "Releases")
            .unwrap()
            .1
            .center();
        click_at(&mut app, &ctx, size, releases_pos);
        let open_releases =
            Action::OpenUrl("https://github.com/ctnkyaumt/Zeus/releases".to_owned());
        assert!(app.actions.contains(&open_releases));
    }
}

#[cfg(test)]
mod deletion_count_tests {
    #[test]
    fn confirmation_counts_include_a_single_selected_message() {
        assert_eq!(
            super::selected_message_count(crate::i18n::Locale::English, 1),
            "1 selected message"
        );
        assert_eq!(
            super::selected_message_count(crate::i18n::Locale::English, 2),
            "2 selected messages"
        );
        for (count, expected) in [
            (1, "1 сообщение выбрано"),
            (2, "2 сообщения выбрано"),
            (5, "5 сообщений выбрано"),
        ] {
            assert_eq!(
                super::selected_message_count(crate::i18n::Locale::Russian, count),
                expected
            );
        }
    }
}
