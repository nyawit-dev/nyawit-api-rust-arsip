# Katalog Komponen Material 3 — pkg/ui

Desain Nyawit API adalah **Material 3** dengan identitas
**obsidian + electric cyan** dipertahankan: surface gelap obsidian,
primary electric cyan. Semua tombol memakai ikon vektor; tidak ada
tombol teks-saja di aplikasi.

Aturan modul tetap: `pkg/ui` hanya berisi token + primitif generik
bersama. Komponen khas fitur tinggal di `pkg/feature/*/src/ui.rs`
dan dibangun dari primitif di sini.

## Token (`pkg/ui/src/theme.rs`)

### Role warna M3

| Role | Nilai | Dipakai untuk |
|---|---|---|
| `primary` / `on_primary` | `#00F0FF` / `#002B33` | tombol filled, indikator tab, ikon aktif |
| `primary_container` / `on_primary_container` | `#004D5C` / `#A5F3FC` | extended FAB (Kirim), brand |
| `secondary` / `on_secondary` | `#67E8F9` / `#083344` | aksen sekunder |
| `secondary_container` / `on_secondary_container` | `#154E5E` / `#C4F1F9` | tombol tonal, chip terpilih, item drawer/rail aktif |
| `tertiary` (+ container) | `#C4B5FD` / `#4C1D95` | aksen ketiga (PATCH, keyword JSON) |
| `surface_dim` | `#0D1117` (obsidian) | latar jendela |
| `surface_container_lowest/low/container/high/highest` | `#090C10` … `#2D333B` | tingkat permukaan kartu/drawer/field |
| `surface_variant` / `on_surface` / `on_surface_variant` | `#30363D` / `#E6EDF3` / `#B3BCC7` | teks utama & sekunder |
| `outline` / `outline_variant` | `#8B949E` / `#30363D` | border tombol outlined, divider |
| `error` / `on_error` / `error_container` | `#FB7185` / `#4C0519` / `#881137` | badge, field error, status gagal |
| `inverse_surface` / `inverse_on_surface` / `inverse_primary` | `#E6EDF3` / `#1C2128` / `#0E7490` | snackbar |

Field lama (`bg`, `mantle`, `surface`, `accent`, `text_muted`, …)
dipertahankan sebagai alias; komponen baru wajib memakai role M3.

### State layer

Hover 8%, focus 12%, pressed 12% (dinaikkan sedikit di tombol),
dragged 16% — warna konten dicampur ke permukaan lewat
`Theme::state_layer` / `theme::mix`. GPUI tidak menyediakan ripple,
jadi pressed memakai campuran lebih kuat sebagai umpan balik tekan
(ripple-like), dipasang lewat `.hover()` / `.active()` / `.focus()`.

### Tipografi (`theme::typography`)

Skala M3 lengkap: `DISPLAY_LARGE/MEDIUM/SMALL`,
`HEADLINE_LARGE/MEDIUM/SMALL`, `TITLE_LARGE/MEDIUM/SMALL`,
`BODY_LARGE/MEDIUM/SMALL`, `LABEL_LARGE/MEDIUM/SMALL`
(ukuran + line-height + weight). Font: Inter (sans),
JetBrains Mono (mono).

### Bentuk & spacing

Radius M3: `XS 4 · SM 8 · MD 12 · LG 16 · XL 28 · FULL 999`.
Spacing ritme 4px: `XS 4 · SM 8 · MD 12 · LG 16 · XL 24`.

## Ikon (`pkg/ui/src/icons.rs`)

Ikon garis vektor 24×24 sebagai SVG inline, dirender GPUI lewat
`svg().data(...)`. GPUI memakai SVG sebagai alpha mask, jadi warna
mengikuti `text_color`: satu aset untuk semua warna/state, tanpa
file eksternal/font ikon, tajam di semua skala.

```rust
use ui::icons::{icon, icon_size, Icon};
icon(Icon::Send, icon_size::MEDIUM, theme.primary) // 18px
Icon::Bolt.element(icon_size::LARGE, theme.on_primary_container) // 24px
```

Ukuran baku: `SMALL 16` (chip), `MEDIUM 18` (tombol),
`LARGE 24` (FAB, rail, drawer, leading field).

Set ikon (33): `send, plus, close, trash, folder, folder-open,
history, settings, save, import, export, play, stop, check,
chevron-down, chevron-right, search, copy, download, refresh,
plug, bolt, key, cookie, globe, code, clock, star, bookmark,
edit, layers, terminal, palette`.

Menambah ikon: varian enum `Icon` + markup di `markup()` +
daftarkan di `Icon::ALL` (test memeriksa nama unik + shell SVG).

## Komponen (`pkg/ui/src/components.rs`)

Semua komponen interaktif mengembalikan `Stateful<Div>` ber-id;
pemanggil memasang `on_mouse_down(cx.listener(...))` sendiri.

| Komponen | Fungsi | Catatan M3 |
|---|---|---|
| `button(theme, id, variant, icon, label)` | `Filled/Tonal/Elevated/Outlined/Text` | radius full, tinggi 40, ikon+label |
| `icon_button` / `icon_button_variant` | `Standard/Filled/Tonal/Outlined`, toggle `selected` | 40×40 radius full |
| `extended_fab(theme, id, icon, label)` | tombol Kirim/Panggil | tinggi 56, radius LG, primary-container, shadow |
| `filter_chip` / `assist_chip` | chip filter (terpilih = check + secondary-container) / assist berikon | tinggi 32, radius SM |
| `card(theme, Elevated/Filled/Outlined)` | kartu | radius MD, permukaan bertingkat |
| `outlined_text_field` / `filled_text_field` | `TextField { label, value, active, mono, supporting, leading, error }` | label + supporting text + ikon leading; filled = indikator bawah |
| `m3_tab(theme, id, icon, label, selected)` | tab | indikator primary 3px radius full |
| `navigation_rail_item` | item rail | indikator pill 56×32 + label |
| `navigation_drawer_item` | item drawer | baris pill 56, aktif secondary-container |
| `switch(theme, id, on)` | switch | track 52×32, thumb + check saat on |
| `checkbox(theme, id, checked)` | checkbox | 18px, primary + check |
| `divider(theme)` | garis pemisah | outline-variant 1px |
| `badge` / `dot_badge` | badge angka / titik | error / warna bebas (dirty) |
| `snackbar(theme, id, icon, pesan, aksi)` | snackbar | inverse-surface, shadow |
| `dialog_surface(theme, judul, isi)` | permukaan dialog | radius XL, surface-container-high |
| `section_title(theme, icon, label)` | judul seksi | ikon primary + title-small |
| `primary_button` / `ghost_button` / `text_field` / `panel` | alias kompatibilitas lama | jangan dipakai di kode baru — wajib berikon |

## Pemakaian di aplikasi

- **Shell (app)**: navigation rail (Semua/Koleksi/Env/Cookie/
  Riwayat/Settings, memfilter drawer) + drawer obsidian, tab
  request pill berikon + titik dirty, icon button tutup tab,
  tombol Tab tonal berikon plus, Settings outlined berikon,
  panel Settings kartu elevated + switch M3, status bar berikon bolt.
- **Editor**: chip method berikon chevron-down + opsi chip method
  berwarna, URL outlined field berikon globe + supporting text,
  extended FAB Kirim/Hubungkan/Panggil (ikon send/plug/bolt),
  tab M3 berikon (Params/Headers/Auth/Body/GraphQL), tombol
  auth/body/kind outlined berikon, GraphQL introspection filled
  berikon search, builder tonal berikon code, chip field root.
- **Collections**: drawer item folder/send + chip method, tombol
  auth tonal berikon key, simpan auth filled berikon save, import
  filled field + tombol filled berikon import.
- **Environments**: drawer item globe/check, tombol Baru tonal
  plus, Simpan filled save, Hapus outlined trash, edit filled field.
- **Cookies**: kartu filled berikon cookie + badge flag, icon
  button trash, Bersihkan text-button trash, tambah filled field.
- **History**: baris pill clock + chip method + badge status,
  Bersihkan text-button trash.
- **Response**: chip SSE play/stop, chip Pretty/Raw filter,
  Bersihkan log trash, viewer kartu outlined.
- **WebSocket**: chip state bertitik, Hubungkan filled plug,
  Putuskan outlined stop, Ping tonal bolt, FAB Kirim pesan send,
  log berikon arah (send/download/clock).
- **gRPC**: FAB Panggil bolt, Daftar method tonal layers, chip
  sumber skema filter, baris method code+chevron, hasil kartu.

## Screenshot

`docs/screenshots/*.png` adalah **mockup PIL dari token desain
ini** (rail, drawer, chip, FAB, tab indikator), bukan tangkapan
layar asli — jendela GPUI asli perlu desktop untuk diambil.
