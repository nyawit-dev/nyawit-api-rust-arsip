//! Instrumentasi waktu koneksi HTTP pada koneksi aktual reqwest.
//!
//! Dua titik ukur dipasang ke client reqwest (lihat
//! `crate::tls::build_client_for_url_timed`):
//!
//! - [`TimingResolver`]: resolver DNS kustom yang mencatat durasi
//!   resolusi nama, lalu meneruskan ke resolver sistem yang sama
//!   seperti bawaan reqwest (`tokio::net::lookup_host`).
//! - [`TimingLayer`]: layer tower pembungkus connector reqwest;
//!   future-nya selesai saat koneksi siap dipakai, jadi durasinya
//!   adalah seluruh pembentukan koneksi (DNS + TCP + TLS + CONNECT
//!   proxy bila ada).
//!
//! TCP dan TLS tidak bisa dipisah dari luar: reqwest tidak
//! mengekspos titik di antara keduanya, jadi fase koneksi yang
//! dilaporkan adalah gabungan TCP+TLS di luar DNS. Mengarang
//! pemisahnya (probe koneksi terpisah / timestamp verifier TLS)
//! akan menghasilkan angka yang tidak mengukur koneksi yang
//! benar-benar dipakai request.
//!
//! [`TimingRecorder`] mengakumulasi per percobaan: engine memanggil
//! `begin_attempt` sebelum tiap `send` (hop redirect / retry auth)
//! dan membaca `snapshot` sesudah header response diterima. Bila
//! koneksi dipakai ulang dari pool, connector tidak dipanggil dan
//! fase koneksi kosong — itu memang yang terjadi.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};

/// Akumulator durasi DNS + pembentukan koneksi per percobaan.
#[derive(Debug, Default)]
pub struct TimingRecorder {
    state: Mutex<RecorderState>,
}

#[derive(Debug, Default)]
struct RecorderState {
    dns_total: Duration,
    dns_calls: u32,
    connect_total: Duration,
    connect_calls: u32,
}

/// Hasil ukur fase koneksi satu percobaan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AttemptConnectionTiming {
    /// Durasi resolusi DNS; `None` bila resolver tidak dipanggil
    /// (host IP langsung, koneksi dipakai ulang, DNS oleh proxy).
    pub dns: Option<Duration>,
    /// Pembentukan koneksi di luar DNS (TCP+TLS+proxy CONNECT);
    /// `None` bila koneksi dipakai ulang dari pool.
    pub connect: Option<Duration>,
    /// Seluruh waktu pembentukan koneksi termasuk DNS, untuk
    /// mengurangi fase menunggu (TTFB) dari waktu percobaan.
    pub connection_total: Duration,
}

impl TimingRecorder {
    /// Recorder kosong siap dipakai satu pengiriman.
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Mulai percobaan baru: akumulator fase koneksi dikosongkan
    /// agar snapshot hanya berisi hop terakhir.
    pub fn begin_attempt(&self) {
        if let Ok(mut state) = self.state.lock() {
            *state = RecorderState::default();
        }
    }

    fn record_dns(&self, elapsed: Duration) {
        if let Ok(mut state) = self.state.lock() {
            state.dns_total += elapsed;
            state.dns_calls += 1;
        }
    }

    fn record_connect(&self, elapsed: Duration) {
        if let Ok(mut state) = self.state.lock() {
            state.connect_total += elapsed;
            state.connect_calls += 1;
        }
    }

    /// Fase koneksi percobaan berjalan sejauh ini.
    #[must_use]
    pub fn snapshot(&self) -> AttemptConnectionTiming {
        let Ok(state) = self.state.lock() else {
            return AttemptConnectionTiming::default();
        };
        AttemptConnectionTiming {
            dns: (state.dns_calls > 0).then_some(state.dns_total),
            connect: (state.connect_calls > 0)
                .then(|| state.connect_total.saturating_sub(state.dns_total)),
            connection_total: state.connect_total,
        }
    }
}

/// Resolver DNS yang mencatat durasi resolusi ke recorder, dengan
/// perilaku sama seperti resolver bawaan reqwest: alamat hasil
/// lookup sistem berport 0, port diganti reqwest sesuai skema/URL.
#[derive(Debug)]
pub struct TimingResolver {
    recorder: Arc<TimingRecorder>,
}

impl TimingResolver {
    /// Resolver baru yang mencatat ke `recorder`.
    #[must_use]
    pub fn new(recorder: Arc<TimingRecorder>) -> Self {
        Self { recorder }
    }
}

impl Resolve for TimingResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let recorder = Arc::clone(&self.recorder);
        Box::pin(async move {
            let started = Instant::now();
            let result = tokio::net::lookup_host((name.as_str(), 0)).await;
            recorder.record_dns(started.elapsed());
            let addrs: Addrs = Box::new(result?.collect::<Vec<_>>().into_iter());
            Ok(addrs)
        })
    }
}

/// Layer tower pembungkus connector reqwest yang mencatat durasi
/// pembentukan koneksi ke recorder. Generik atas service dalam
/// karena tipe request/response connector reqwest tidak publik.
#[derive(Debug, Clone)]
pub struct TimingLayer {
    recorder: Arc<TimingRecorder>,
}

impl TimingLayer {
    /// Layer baru yang mencatat ke `recorder`.
    #[must_use]
    pub fn new(recorder: Arc<TimingRecorder>) -> Self {
        Self { recorder }
    }
}

impl<S> tower::Layer<S> for TimingLayer {
    type Service = TimingService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        TimingService {
            inner,
            recorder: Arc::clone(&self.recorder),
        }
    }
}

/// Service connector terbungkus pencatat waktu; lihat [`TimingLayer`].
#[derive(Debug, Clone)]
pub struct TimingService<S> {
    inner: S,
    recorder: Arc<TimingRecorder>,
}

impl<S, Req> tower::Service<Req> for TimingService<S>
where
    S: tower::Service<Req>,
    S::Future: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future =
        Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send + 'static>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Req) -> Self::Future {
        let recorder = Arc::clone(&self.recorder);
        let future = self.inner.call(request);
        Box::pin(async move {
            let started = Instant::now();
            let result = future.await;
            recorder.record_connect(started.elapsed());
            result
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr as _;

    #[test]
    fn snapshot_kosong_saat_koneksi_dipakai_ulang() {
        let recorder = TimingRecorder::new();
        recorder.begin_attempt();
        let snapshot = recorder.snapshot();
        assert_eq!(snapshot.dns, None);
        assert_eq!(snapshot.connect, None);
        assert_eq!(snapshot.connection_total, Duration::ZERO);
    }

    #[test]
    fn connect_di_luar_dns_dan_reset_per_percobaan() {
        let recorder = TimingRecorder::new();
        recorder.record_dns(Duration::from_millis(10));
        recorder.record_connect(Duration::from_millis(60));
        let snapshot = recorder.snapshot();
        assert_eq!(snapshot.dns, Some(Duration::from_millis(10)));
        assert_eq!(snapshot.connect, Some(Duration::from_millis(50)));
        assert_eq!(snapshot.connection_total, Duration::from_millis(60));

        recorder.begin_attempt();
        assert_eq!(recorder.snapshot(), AttemptConnectionTiming::default());
    }

    #[tokio::test]
    async fn resolver_mencatat_dns_localhost() {
        let recorder = TimingRecorder::new();
        let resolver = TimingResolver::new(Arc::clone(&recorder));
        let name = Name::from_str("localhost").expect("nama valid");
        let addrs: Vec<_> = resolver
            .resolve(name)
            .await
            .expect("localhost ter-resolve")
            .collect();
        assert_ne!(addrs, [] as [std::net::SocketAddr; 0]);
        assert!(recorder.snapshot().dns.is_some());
    }
}
