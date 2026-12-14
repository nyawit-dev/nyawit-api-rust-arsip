//! Kontrak Screen ala Voyager + navigator stack murni.

/// Identitas layar: route, judul, ikon glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ScreenIdentity {
    pub(crate) route: &'static str,
    pub(crate) title: &'static str,
    pub(crate) glyph: &'static str,
}

/// Kontrak layar: class struct + model sendiri + intent + lifecycle.
/// Render dilakukan shell dari model layar (GPUI Entity di shell).
#[allow(dead_code)]
pub(crate) trait Screen {
    type Model;
    type Intent;
    fn identity() -> ScreenIdentity;
    fn on_enter(_model: &mut Self::Model) {}
    fn on_exit(_model: &mut Self::Model) {}
}

/// Navigator stack: push/pop/replace, back ke akar bila kosong.
#[derive(Clone, Debug, Default)]
pub(crate) struct Navigator {
    stack: Vec<&'static str>,
}

impl Navigator {
    pub(crate) fn new(root: &'static str) -> Self {
        Self { stack: vec![root] }
    }
    pub(crate) fn current(&self) -> &'static str {
        self.stack.last().copied().unwrap_or("workbench")
    }
    pub(crate) fn push(&mut self, route: &'static str) {
        if self.current() != route {
            self.stack.push(route);
        }
    }
    pub(crate) fn pop(&mut self) -> &'static str {
        if self.stack.len() > 1 {
            self.stack.pop();
        }
        self.current()
    }
    #[allow(dead_code)]
    pub(crate) fn replace(&mut self, route: &'static str) {
        if let Some(top) = self.stack.last_mut() {
            *top = route;
        } else {
            self.stack.push(route);
        }
    }
}

/// Registry layar: tambah layar = satu baris di sini.
#[allow(dead_code)]
pub(crate) const REGISTRY: &[ScreenIdentity] = &[
    ScreenIdentity {
        route: "workbench",
        title: "Workbench",
        glyph: "◈",
    },
    ScreenIdentity {
        route: "settings",
        title: "Pengaturan",
        glyph: "⚙",
    },
    // Layar streaming (class Screen di `workbench::streaming`).
    ScreenIdentity {
        route: "websocket",
        title: "WebSocket",
        glyph: "⇄",
    },
    ScreenIdentity {
        route: "sse",
        title: "Server-Sent Events",
        glyph: "≋",
    },
    ScreenIdentity {
        route: "grpc",
        title: "gRPC",
        glyph: "⬡",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigator_stack() {
        let mut nav = Navigator::new("workbench");
        nav.push("settings");
        assert_eq!(nav.current(), "settings");
        assert_eq!(nav.pop(), "workbench");
        assert_eq!(nav.pop(), "workbench");
        nav.replace("settings");
        assert_eq!(nav.current(), "settings");
        assert_eq!(REGISTRY.len(), 5);
    }
}
