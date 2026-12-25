//! Use the library's blocking API; the archive keeps no copy of the list.

use super::*;

impl Worker {
    pub(super) fn publish_blocklist(&self, error: Option<crate::blocking::Failure>) {
        self.emit(Event::Blocklist {
            state: self.blocklist.clone(),
            error,
        });
    }

    pub(super) fn fetch_blocklist(&mut self) {
        let Some(client) = self.connected_client() else {
            return;
        };
        if self.blocklist.loading || self.blocklist.pending {
            return;
        }
        self.blocklist.loading = true;
        self.blocklist.failed = false;
        self.blocklist.generation = self.blocklist.generation.wrapping_add(1);
        let generation = self.blocklist.generation;
        self.publish_blocklist(None);
        let commands = self.commands.clone();
        tokio::spawn(async move {
            let result = client
                .blocking()
                .get_blocklist()
                .await
                .map(|entries| {
                    entries
                        .into_iter()
                        .map(|entry| entry.jid.to_non_ad_string())
                        .collect()
                })
                .map_err(|_| ());
            let _ = commands.send(Command::BlocklistFetched { generation, result });
        });
    }

    pub(super) async fn blocklist_fetched(
        &mut self,
        generation: u64,
        result: Result<Vec<ChatId>, ()>,
    ) {
        if generation != self.blocklist.generation {
            return;
        }
        self.blocklist.failed = result.is_err();
        if let Ok(entries) = result {
            let mut ids = HashSet::new();
            for id in entries {
                if let Some(jid) = Self::jid_of(&id) {
                    let id = self.canonical_sync_chat(&jid).await;
                    if crate::blocking::eligible(&id, self.me_pn.as_deref(), self.me_lid.as_deref())
                    {
                        ids.insert(id);
                    }
                }
            }
            self.blocklist.ids = Some(ids);
        }
        self.blocklist.loading = false;
        self.publish_blocklist(None);
    }

    pub(super) fn set_blocked(&mut self, chat: ChatId, blocked: bool) {
        let chat = self.canonical_str(&chat);
        if !crate::blocking::eligible(&chat, self.me_pn.as_deref(), self.me_lid.as_deref()) {
            return;
        }
        let (Some(client), Some(jid)) = (self.connected_client(), Self::jid_of(&chat)) else {
            self.publish_blocklist(Some(crate::blocking::Failure::Offline));
            return;
        };
        // Unblocking names the privacy ids we know for the number: the
        // library resolves a phone number through its own mapping and
        // refuses without one, while a privacy-id unblock needs no
        // mapping, and ours may be known when the library's is not
        // (#1420). A block names the canonical jid alone, as before.
        let targets = if blocked {
            vec![jid]
        } else {
            self.unblock_targets(&jid)
        };
        let Some(generation) = self.blocklist.begin_change() else {
            return;
        };
        self.publish_blocklist(None);
        let commands = self.commands.clone();
        tokio::spawn(async move {
            // Every name the unblock tries gets its request; the change
            // counts as made when at least one was accepted, and the
            // refetch that follows a success shows the server's list.
            let mut accepted = false;
            for target in &targets {
                let attempt = if blocked {
                    client.blocking().block(target).await
                } else {
                    client.blocking().unblock(target).await
                };
                accepted |= attempt.is_ok();
            }
            let result = accepted.then_some(()).ok_or(());
            let _ = commands.send(Command::BlockedSet {
                generation,
                chat,
                blocked,
                result,
            });
        });
    }

    /// The jids an unblock should name: every privacy id the archive
    /// mapping knows for a phone number, so the request does not depend
    /// on the library having learned the same mapping, and never picks
    /// just one of several privacy ids a number may have had (#1420).
    /// Without a known mapping the phone number itself is the only name.
    fn unblock_targets(&self, jid: &Jid) -> Vec<Jid> {
        if jid.is_lid() {
            return vec![jid.clone()];
        }
        let number = jid.user_base();
        let mut targets: Vec<Jid> = self
            .lid_to_pn
            .iter()
            .filter(|(_, known)| *known == number)
            .filter_map(|(lid, _)| format!("{lid}@lid").parse().ok())
            .collect();
        if targets.is_empty() {
            return vec![jid.clone()];
        }
        targets.sort_by_key(|target| target.to_non_ad_string());
        targets
    }

    pub(super) fn blocked_set(
        &mut self,
        generation: u64,
        chat: ChatId,
        blocked: bool,
        result: Result<(), ()>,
    ) {
        if generation != self.blocklist.generation {
            return;
        }
        self.blocklist.pending = false;
        if result.is_err() {
            self.publish_blocklist(Some(crate::blocking::Failure::Refused));
            return;
        }
        let chat = self.canonical_str(&chat);
        let ids = self.blocklist.ids.get_or_insert_default();
        if blocked {
            ids.insert(chat);
        } else {
            ids.remove(&chat);
        }
        self.publish_blocklist(None);
        self.fetch_blocklist();
    }

    pub(super) fn is_blocked(&self, chat: &str) -> bool {
        self.blocklist.contains(&self.canonical_str(chat))
    }

    /// Restore composed content if the block arrived after the UI queued a send.
    pub(super) fn refuse_blocked(&self, command: Command) {
        let (chat, quoting, unsent) = match command {
            Command::SendText {
                chat,
                text,
                quoting,
                ..
            } => (chat, quoting, Unsent::Text(text)),
            Command::SendLocation {
                chat,
                latitude,
                longitude,
                quoting,
            } => (
                chat,
                quoting,
                Unsent::Location {
                    latitude,
                    longitude,
                },
            ),
            Command::SendFiles {
                chat,
                paths,
                documents,
                view_once,
                caption,
                quoting,
                ..
            } => (
                chat,
                quoting,
                Unsent::Files {
                    paths,
                    documents,
                    view_once,
                    caption,
                },
            ),
            Command::SendImage {
                chat,
                width,
                height,
                rgba,
                view_once,
                caption,
                quoting,
                ..
            } => (
                chat,
                quoting,
                Unsent::Image {
                    width,
                    height,
                    rgba,
                    view_once,
                    caption,
                },
            ),
            Command::SendVoice {
                chat,
                samples,
                quoting,
            } => (chat, quoting, Unsent::Voice(samples)),
            Command::SendSticker { chat, quoting, .. } => (chat, quoting, Unsent::Sticker),
            Command::SendGif { chat, quoting, .. } => (chat, quoting, Unsent::Gif),
            Command::CreatePoll { chat, .. } => {
                self.emit(Event::PollCreated {
                    chat,
                    error: Some("Unblock this contact to send messages.".into()),
                });
                return;
            }
            _ => {
                self.emit(Event::Error(
                    "Unblock this contact to send messages.".into(),
                ));
                return;
            }
        };
        self.refuse(chat, quoting, unsent, Refusal::Blocked);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PEER: &str = "15550002222@s.whatsapp.net";

    #[test]
    fn unblock_names_the_privacy_id_we_know() {
        let (mut worker, _, _, _) = super::super::receipt_tests::worker();
        let pn: Jid = PEER.parse().unwrap();
        assert_eq!(
            worker.unblock_targets(&pn),
            vec![pn.clone()],
            "an unknown mapping keeps the phone number"
        );
        worker.learn_lid("200000000000001", "15550002222");
        let lid: Jid = "200000000000001@lid".parse().unwrap();
        assert_eq!(worker.unblock_targets(&pn), vec![lid.clone()]);
        assert_eq!(worker.unblock_targets(&lid), vec![lid.clone()]);
        // A number with two known privacy ids unblocks both, in a stable
        // order, instead of whichever the map happens to yield first.
        worker.learn_lid("200000000000099", "15550002222");
        let other: Jid = "200000000000099@lid".parse().unwrap();
        assert_eq!(worker.unblock_targets(&pn), vec![lid, other]);
    }
}
