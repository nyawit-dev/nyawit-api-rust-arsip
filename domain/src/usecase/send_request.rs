//! `SendRequestUseCase`: kirim satu request lewat contract
//! `HttpTransport`, lalu nilai assertion-nya.
//!
//! Setara Kotlin:
//! `class SendRequestUseCase @Inject constructor(private val transport: HttpTransport)`
//! dengan `suspend operator fun invoke(...)`. Di Rust dependensi
//! adalah parameter generik `T: HttpTransport` yang diisi tipe
//! konkret oleh composition root (DI manual), dan `execute()`
//! adalah `invoke()`-nya.

use crate::contract::{HttpTransport, TransportError};
use crate::model::models::{ApiRequest, ApiResponse, Settings};
use crate::service::assertions::AssertionResult;
use crate::service::AssertionService;

#[derive(Debug, Clone)]
pub struct SendRequestUseCase<T: HttpTransport> {
    transport: T,
    assertions: AssertionService,
}

impl<T: HttpTransport> SendRequestUseCase<T> {
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            assertions: AssertionService::new(),
        }
    }

    /// Transport yang diinjeksi (untuk jalur khusus pemanggil).
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Kirim request yang sudah disiapkan (variabel tersubstitusi)
    /// dan nilai assertion-nya.
    pub async fn execute(
        &self,
        request: &ApiRequest,
        settings: &Settings,
    ) -> Result<(ApiResponse, Vec<AssertionResult>), TransportError> {
        let response = self.transport.send_with_settings(request, settings).await?;
        let results = self.assertions.evaluate(request, &response);
        Ok((response, results))
    }
}
