//! Small native extensions. No downloaded scripts or separate state.

use crate::api::models::Queue;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct QueueTime {
    pub count: usize,
    pub known_ms: u64,
    pub missing: usize,
}

impl QueueTime {
    pub fn from_queue(queue: &Queue) -> Self {
        let mut time = Self { count: queue.queue.len(), ..Self::default() };
        // The current occurrence lives separately in currently_playing.
        // A later queued copy of the same track still counts.
        for item in &queue.queue {
            let ms = item.duration_ms();
            time.known_ms += u64::from(ms);
            time.missing += usize::from(ms == 0);
        }
        time
    }

    pub fn duration(self) -> String {
        let seconds = self.known_ms / 1000;
        if seconds >= 3600 {
            format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
        } else {
            format!("{}:{:02}", seconds / 60, seconds % 60)
        }
    }
}

#[test]
fn auxnote_queue_time_excludes_the_current_occurrence_and_counts_unknown_lengths() {
    use crate::api::models::{PlayableItem, Track};
    let track = |duration_ms| PlayableItem::Track(Track {
        uri: "spotify:track:repeat".into(),
        duration_ms,
        ..Default::default()
    });
    let current = track(170_000);
    let queue = Queue {
        currently_playing: Some(current.clone()),
        queue: vec![current, track(0), track(90_000)],
    };
    let time = QueueTime::from_queue(&queue);
    assert_eq!((time.count, time.missing, time.known_ms), (3, 1, 260_000));
    assert_eq!(time.duration(), "4:20");
    assert_eq!(QueueTime::from_queue(&Queue::default()), QueueTime::default());
}
