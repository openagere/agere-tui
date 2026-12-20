use agere_tui::app::App;
use agere_tui::message_queue::{self, QueueEvent, QueueItem, ReplacementOutcome};

use crate::support::stub;

fn queued(message_id: &str, text: &str) -> QueueItem {
    QueueItem {
        queue_item_id: Some("queue-1".into()),
        revision: 1,
        ..crate::support::queued(message_id, text)
    }
}

#[test]
fn a_late_edit_copy_queues_after_prompts_already_submitted() {
    let mut app = App::default();
    let client = stub();
    let mut unsent = queued("message-1", "edited");
    unsent.sent = false;
    unsent.replacing = true;
    app.queue.items.push(unsent);

    assert!(message_queue::turn_started(&mut app, &client, "queue-1"));
    message_queue::enqueue_prompt(&mut app, &client, "third".to_string());
    assert_ne!(app.queue.items[1].server_message_id, "message-1");

    message_queue::apply_event(
        &mut app,
        &client,
        QueueEvent::GroupReplaced {
            server_message_id: "message-1".to_string(),
            revision: 1,
            covered: vec![(
                "message-1".to_string(),
                "edited".to_string(),
                Vec::new(),
                None,
            )],
            delivered: vec!["message-1".to_string()],
            outcome: ReplacementOutcome::Consumed,
        },
    );

    assert_eq!(
        app.queue
            .items
            .iter()
            .map(|item| item.prompt.text.as_str())
            .collect::<Vec<_>>(),
        ["third", "edited"]
    );
    assert_ne!(app.queue.items[0].server_message_id, "message-1");
    assert_ne!(
        app.queue.items[1].server_message_id,
        app.queue.items[0].server_message_id
    );
}
