use crate::uci::UciClient;

impl UciClient {
    pub(crate) fn run_stop(&mut self, _parameters: &[&str]) {
        if let Some(search) = &self.current_search {
            search.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uci::SearchHandle;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::thread;

    #[test]
    fn should_set_cancellation_token_on_stop() {
        let mut uci_client = UciClient::new();
        let cancel = Arc::new(AtomicBool::new(false));
        uci_client.current_search = Some(SearchHandle::new(Arc::clone(&cancel), thread::current()));

        uci_client.run_stop(&[]);

        assert!(cancel.load(Ordering::Relaxed));
    }

    #[test]
    fn should_not_panic_when_no_search_is_running() {
        let mut uci_client = UciClient::new();

        uci_client.run_stop(&[]);

        assert!(uci_client.current_search.is_none());
    }
}
