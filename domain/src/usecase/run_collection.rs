//! `RunCollectionUseCase`: jalankan semua request collection
//! berurutan (substitusi env + inherit auth collection per request),
//! laporkan tiap hasil lewat callback agar pemanggil (CLI/GUI)
//! bebas mencetak/mencatat riwayat dengan caranya sendiri.

use crate::contract::{HttpTransport, TransportError};
use crate::model::models::{ApiRequest, ApiResponse, Collection, Environment, Settings};
use crate::service::assertions::AssertionResult;
use crate::service::{AssertionService, VariableService};
use crate::usecase::send_request::SendRequestUseCase;

#[derive(Debug, Clone)]
pub struct RunCollectionUseCase<T: HttpTransport> {
    send_request: SendRequestUseCase<T>,
    variables: VariableService,
    assertions: AssertionService,
}

impl<T: HttpTransport> RunCollectionUseCase<T> {
    pub fn new(transport: T) -> Self {
        Self {
            send_request: SendRequestUseCase::new(transport),
            variables: VariableService::new(),
            assertions: AssertionService::new(),
        }
    }

    /// `true` bila semua assertion semua request lulus. Callback
    /// dipanggil setelah tiap request selesai dengan request yang
    /// sudah disiapkan, response, dan hasil assertion-nya.
    pub async fn execute<F>(
        &self,
        collection: &Collection,
        env: &Environment,
        settings: &Settings,
        mut on_result: F,
    ) -> Result<bool, TransportError>
    where
        F: FnMut(&ApiRequest, &ApiResponse, &[AssertionResult]),
    {
        let mut all_passed = true;
        for request in &collection.requests {
            let prepared =
                self.variables
                    .prepare_collection_request(request, env, Some(&collection.auth));
            let (response, results) = self.send_request.execute(&prepared, settings).await?;
            all_passed &= self.assertions.all_passed(&results);
            on_result(&prepared, &response, &results);
        }
        Ok(all_passed)
    }
}
