//! Asking the model for a commit message, a guided review, or a conflict resolution.

use std::sync::mpsc::Sender;

use crate::state::GenMsg;

mod claude;
mod diff;
mod prompt;
mod provider;
mod reply;
mod stats;
mod stream;

pub use claude::{
    ClaudeModel, claude_models, prime_claude_models_async, run_claude_check, served_claude_models,
};
pub use prompt::{GIVE_UP_PHRASE, build_conflict_hunk_prompt};
pub use provider::{
    clear_saved_llm_settings, config_file_display, configured_claude_model, current_model,
    env_model_active, save_llm_settings,
};

/// What an answer says when the server stopped it at the budget rather than at
/// the end.
///
/// An answer that was cut off reads exactly like one that finished, so anything
/// a person will act on says so in the text itself rather than only in a status
/// line that has since expired.
pub const TRUNCATED_NOTE: &str = "\u{2026} [cut off at the token budget]";
pub use stats::{
    GenStats, LlmPhase, expected_prefill_for, forget_last_stats, last_stats, phase, progress,
};
pub use stream::error_means_unreachable;

use prompt::{
    build_commit_prompt, build_conventions_prompt, build_guided_final_prompt,
    build_guided_final_recheck_prompt, build_guided_overview_prompt,
    build_guided_step_recheck_system_prompt, build_guided_step_system_prompt,
};
pub use prompt::{
    build_guided_chat_file_read, build_guided_chat_prompt, build_guided_chat_redo,
    build_guided_question_check_prompt, build_threads_chat_next, build_threads_chat_prompt,
};
use reply::parse_conventions;
use stream::{ChatMessage, ChatTask, stream_messages, stream_prompt};

/// Stream the commit message from the model, routing reasoning chunks to
/// [`GenMsg::Thinking`] and content chunks to [`GenMsg::Output`].
/// Ends with a [`GenMsg::Done`] or [`GenMsg::Error`].
pub fn stream_commit_message(diff: String, tx: Sender<GenMsg>) {
    let settings = crate::settings::load();
    stream_prompt(
        build_commit_prompt(&diff, &settings),
        ChatTask::new(false),
        reply::COMMIT,
        tx,
    );
}

/// Derives this checkout's writing conventions — the language its commit
/// messages are written in, and candidate shapes for their format — from recent
/// history, and reports them on `tx` as a single
/// [`SettingsSuggestMsg`](crate::state::SettingsSuggestMsg).
pub fn suggest_repo_conventions(history: String, tx: Sender<crate::state::SettingsSuggestMsg>) {
    use crate::state::SettingsSuggestMsg;
    let (gen_tx, gen_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        stream_prompt(
            build_conventions_prompt(&history),
            ChatTask::new(false),
            reply::CONVENTIONS,
            gen_tx,
        );
    });

    let mut output = String::new();
    let mut error = None;
    while let Ok(msg) = gen_rx.recv() {
        match msg {
            GenMsg::Output(chunk) => output.push_str(&chunk),
            GenMsg::Reset => output.clear(),
            // A shape cut off mid-line still parses as a shape, and would be
            // offered as the house style with nothing saying it is half of one.
            GenMsg::Done { stats, .. } if stats.truncated => {
                error = Some("conventions answer cut off at the token budget".to_string());
            }
            GenMsg::Done { text, .. } => output = text,
            GenMsg::Error(message) => error = Some(message),
            _ => {}
        }
    }
    let _ = tx.send(match error {
        Some(message) => SettingsSuggestMsg::Error(message),
        None => {
            let (language, shapes) = parse_conventions(&output);
            SettingsSuggestMsg::Done { language, shapes }
        }
    });
}

/// The overview goes in the system prompt, which stays the same for the whole walk and so is cached.
pub fn stream_guided_step(overview: String, file: String, tx: Sender<GenMsg>) {
    let messages = vec![
        ChatMessage {
            role: "system",
            content: build_guided_step_system_prompt(&overview, &crate::settings::load()),
        },
        ChatMessage {
            role: "user",
            content: file,
        },
    ];
    stream_messages(messages, ChatTask::new(false), reply::REVIEW_CHAT, tx);
}

/// A file read again after the reviewer changed it: what became of the
/// findings still open, and what the edit broke on the lines it changed.
pub fn stream_guided_step_recheck(overview: String, file: String, tx: Sender<GenMsg>) {
    let messages = vec![
        ChatMessage {
            role: "system",
            content: build_guided_step_recheck_system_prompt(&overview, &crate::settings::load()),
        },
        ChatMessage {
            role: "user",
            content: file,
        },
    ];
    stream_messages(messages, ChatTask::new(false), reply::REVIEW_CHAT, tx);
}

/// What a guided review opens on: the plan its walk modes order the files by.
pub fn stream_guided_overview(context: String, tx: Sender<GenMsg>) {
    stream_prompt(
        build_guided_overview_prompt(&context, &crate::settings::load()),
        ChatTask::new(false),
        reply::REVIEW_CHAT,
        tx,
    );
}

/// The whole change read across its files, after the walk through them.
pub fn stream_guided_final(context: String, tx: Sender<GenMsg>) {
    stream_prompt(
        build_guided_final_prompt(&context, &crate::settings::load()),
        ChatTask::new(false),
        reply::REVIEW_CHAT,
        tx,
    );
}

/// The whole change read again after the reviewer changed it.
pub fn stream_guided_final_recheck(context: String, tx: Sender<GenMsg>) {
    stream_prompt(
        build_guided_final_recheck_prompt(&context, &crate::settings::load()),
        ChatTask::new(false),
        reply::REVIEW_CHAT,
        tx,
    );
}

/// A question about the step on screen, with what was already said about it.
/// Ask for the merged lines that replace one conflict, and report them on `tx`
/// as an ordinary generation.
///
/// Reasoning is off: the answer is other people's code put back together, and
/// a model that deliberates about it spends its budget arguing rather than
/// merging. A conflict that needs the arguing is one to hand to claude instead.
/// Put one conflict, already written up by [`build_conflict_hunk_prompt`], to
/// the model. The prompt is built by the caller so that what the model
/// was shown can be logged next to what it answered.
pub fn stream_conflict_hunk(prompt: String, tx: Sender<GenMsg>) {
    stream_prompt(prompt, ChatTask::new(false), reply::CONFLICT_HUNK, tx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commit_message_is_written_without_reasoning_first() {
        let task = ChatTask::new(false);

        assert!(!task.thinking);
    }
}
