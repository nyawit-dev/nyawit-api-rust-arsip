//! Service infrastruktur: hal yang bukan transport/repository —
//! pengambilan token `OAuth2`, pembangunan client TLS (proxy/CA/
//! mTLS), dan logging.

pub mod ai;
pub mod git;
pub mod logging;
pub mod mock_server;
pub mod net;
pub mod oauth2;
pub mod scripting;
pub mod system;
pub mod tls;
pub mod watch;
