use crate::api::client::ApiClient;
use crate::app::Message;
use futures::stream::BoxStream;
use futures::StreamExt as _;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

// Wraps Arc<ApiClient> to make it hashable by pointer address.
// When a new Arc is allocated (reconnect), the hash changes and
// iced restarts the subscription.
struct ClientKey(Arc<ApiClient>);

impl Hash for ClientKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.0) as usize).hash(state);
    }
}

pub fn subscription(client: Arc<ApiClient>) -> iced::Subscription<Message> {
    iced::Subscription::run_with(ClientKey(client), event_stream)
}

fn event_stream(key: &ClientKey) -> BoxStream<'static, Message> {
    let client = key.0.clone();
    futures::stream::unfold((client, 0u64), |(client, since)| async move {
        match client.get_events(since, 30).await {
            Ok(events) => {
                let last_id = events.last().map(|e| e.id).unwrap_or(since);
                Some((Message::SyncthingEvents(events), (client, last_id.max(since))))
            }
            Err(_) => {
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                Some((Message::ConnectionLost, (client, since)))
            }
        }
    })
    .boxed()
}
