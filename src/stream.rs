//! A stream fed by a task: the task is given the sending end of a
//! channel and the stream yields what it sends, for as long as the
//! stream is followed. Dropping the stream drops the task.

use std::future::Future;

use futures::channel::mpsc;
use futures::{Stream, StreamExt, stream};

/// The stream of what `task` sends, through a channel holding up to
/// `size` items it has not been asked for yet. It ends when the task
/// does.
pub fn channel<T, F>(
    size: usize,
    task: impl FnOnce(mpsc::Sender<T>) -> F,
) -> impl Stream<Item = T> + Send
where
    T: Send,
    F: Future<Output = ()> + Send,
{
    let (sender, receiver) = mpsc::channel(size);
    // The task is polled as part of the stream and yields nothing
    // itself; once it finishes, its sender is gone and the stream ends.
    let task = stream::once(task(sender)).filter_map(|()| async { None });
    stream::select(receiver, task)
}

#[cfg(test)]
mod tests {
    use futures::SinkExt;

    use super::*;

    #[tokio::test]
    async fn yields_what_the_task_sends_and_ends_with_it() {
        let sent: Vec<u8> = channel(1, |mut output| async move {
            for item in [1, 2, 3] {
                let _ = output.send(item).await;
            }
        })
        .collect()
        .await;

        assert_eq!(sent, [1, 2, 3]);
    }
}
