use libmdns::{Responder, Service};
use log::debug;

use crate::pointer;

/// An mDNS Responder. Used to announce the Accessory's name and HAP TXT records to potential controllers.
pub struct MdnsResponder {
    config: pointer::Config,
    responder: Responder,
    service: Option<Service>,
    task: Option<Box<dyn futures::Future<Output = ()> + Unpin + std::marker::Send>>,
}

impl MdnsResponder {
    /// Creates a new mDNS Responder.
    pub async fn new(config: pointer::Config) -> Self {
        let (responder, task) = libmdns::Responder::with_default_handle().expect("creating mDNS responder");

        MdnsResponder {
            config,
            responder,
            service: None,
            task: Some(task),
        }
    }

    /// Derives new mDNS TXT records from the server's `Config`.
    pub async fn update_records(&mut self) {
        debug!("attempting to set mDNS records");

        self.service = None;

        let c = self.config.lock().await;

        let name = c.name.clone();
        let port = c.port;
        let tr = c.txt_records();

        drop(c);

        self.service = Some(self.responder.register("_hap._tcp".into(), name, port, &[
            &tr[0], &tr[1], &tr[2], &tr[3], &tr[4], &tr[5], &tr[6], &tr[7],
        ]));

        debug!("setting mDNS records: {:?}", &tr);
    }

    /// Unregisters the service while the responder task is still alive.
    ///
    /// EdgeLinkd patch: see `3rd-party/hap-rs/PATCHES.md`. libmdns' `Service` drop sends a
    /// goodbye packet through a channel owned by the responder task and panics when that task
    /// is already gone, which is exactly what happens when a server is aborted mid-flight.
    /// Dropping the service here first (while the task still runs) shuts the announcement
    /// down cleanly.
    pub fn stop(&mut self) { self.service = None; }

    /// Returns the mDNS task to throw on a scheduler.
    pub fn run_handle(&mut self) -> Box<dyn futures::Future<Output = ()> + Unpin + std::marker::Send> {
        match self.task.take() {
            Some(task) => task,
            // if the task handle is gone, recreate the whole responder
            None => {
                let (responder, task) = libmdns::Responder::with_default_handle().expect("creating mDNS responder");
                self.responder = responder;

                task
            },
        }
    }
}
