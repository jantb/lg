//! Handing a chat request to the model and splitting its answer into messages.

use std::sync::mpsc::Sender;

use crate::state::GenMsg;

use super::reply::Finalizer;

pub struct ChatMessage {
    pub role: &'static str,
    pub content: String,
}

/// One task's generation settings: whether it should reason first.
#[derive(Clone, Copy)]
pub struct ChatTask {
    pub thinking: bool,
}

impl ChatTask {
    /// A task that reasons first when `thinking` says so, unless
    /// `LG_LLM_THINKING` decides for every task.
    pub fn new(thinking: bool) -> Self {
        Self {
            thinking: thinking_override().unwrap_or(thinking),
        }
    }
}

/// `LG_LLM_THINKING` forces reasoning on or off for every task; anything that
/// does not read as a boolean leaves each task's own choice alone.
fn thinking_override() -> Option<bool> {
    match std::env::var("LG_LLM_THINKING")
        .ok()?
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "1" | "true" | "on" | "yes" => Some(true),
        "0" | "false" | "off" | "no" => Some(false),
        _ => None,
    }
}

pub fn stream_prompt(prompt: String, task: ChatTask, finalizer: Finalizer, tx: Sender<GenMsg>) {
    stream_messages(
        vec![ChatMessage {
            role: "user",
            content: prompt,
        }],
        task,
        finalizer,
        tx,
    );
}

pub fn stream_messages(
    messages: Vec<ChatMessage>,
    task: ChatTask,
    finalizer: Finalizer,
    tx: Sender<GenMsg>,
) {
    super::claude::stream_claude(messages, task, finalizer, tx);
}

/// The word every "could not reach the model" error carries, so that a
/// consumer can tell it from a model that answered with a refusal.
pub(super) const UNREACHABLE: &str = "unreachable";

/// Whether a [`GenMsg::Error`] message means the model could not be reached
/// at all, as opposed to a model that was reached and turned the request
/// down. The first says nothing else will get through either; the second says
/// nothing about the next request.
pub fn error_means_unreachable(message: &str) -> bool {
    message.contains(&format!(" {UNREACHABLE}: "))
}
