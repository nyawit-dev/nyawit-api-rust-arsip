# Katalog Komponen & Style Tema — pkg/ui

Tema Nyawit API adalah **sistem style komponen** seperti
launcher-tv (keputusan pengguna 2026-12-14): tema bukan ganti
warna, tiap style punya bahasa komponen sendiri — bentuk,
border, shadow, indikator tab, indikator navigasi, bentuk text
field, backdrop, dan tipografi label — di balik kontrak bersama
`ThemeStyle`. Semua tombol memakai ikon vektor; tidak ada tombol
teks-saja di aplikasi.

Aturan modul tetap: `pkg/ui` hanya berisi token + primitif generik
bersama. Komponen khas fitur tinggal di `pkg/feature/*/src/ui.rs`
dan dibangun dari kontrak/primitif di sini. **Fitur tidak boleh
meng-hardcode komponen Material 3**: fungsi `components::*`
men-dispatch ke `theme.style()`, helper UI fitur memakai
`theme.tokens()`, dan shell menyalurkan tema sebagai state ke
semua fitur/tab (`set_theme`) sehingga switch di Settings
berlaku live. Pilihan tersimpan `theme_style: <slug>` di
settings.yaml (domain `Settings.theme_style`; settings lama
tanpa field = Material 3).

## Kontrak `ThemeStyle` (`pkg/ui/src/style.rs`)

Setiap style menyediakan SEMUA komponen ini:

```rust
pub trait ThemeStyle {
    fn id(&self) -> StyleId;
    fn tokens(&self) -> StyleTokens; // palet + token struktural
    fn button(...) -> Stateful<Div>;
    fn icon_button(...) -> Stateful<Div>;
    fn fab(...) -> Stateful<Div>;
    fn chip(...) -> Stateful<Div>;
    fn card(...) -> Div;
    fn panel(...) -> Div;
    fn text_field(...) -> Stateful<Div>;
    fn tab(...) -> Stateful<Div>;
    fn nav_item(..., placement: NavPlacement) -> Stateful<Div>; // rail/drawer
    fn backdrop(...) -> Div; // akar jendela + dekorasi style
}
pub fn style_of(id: StyleId) -> &'static dyn ThemeStyle // match exhaustive
```

Registry exhaustive: menambah style baru memaksa token +
semua komponennya didefinisikan (test memeriksa registry,
slug roundtrip, dan token tiap style berbeda bukan hanya
warna). Token struktural (`StyleTokens`): radius
button/card/chip/field/nav/fab, `border_width`, `shadow`
(Elevation/GlassGlow/OffsetHard/Neumorphic/None/Hairline),
`tab` (Indicator/Pill/Block/InsetPill/Bracket/Underline),
`nav` (Pill/GlassPill/BlockBar/SoftInset/PromptBar/
HairlineBar), `field` (Outlined/Glass/Boxed/Inset/
TerminalBox/Underline), `backdrop` (Flat/Aurora/Paper/
SoftWash/Scanlines/LightFlat), `uppercase_labels`,
`mono_labels`, `translucent`, `label_weight`, plus palet
`Theme` style itu.

## Katalog style (6)

| Style | Slug | Bahasa komponen |
|---|---|---|
| **Material 3** | `material3` | Obsidian/cyan (identitas sejak v0.5.0): button pill, kartu radius 12, chip radius 8, field outlined/filled, tab indikator primary 3px, nav pill secondary-container, elevasi shadow M3, backdrop obsidian polos |
| **Glass** | `glass` | Lapisan translusen (alpha permukaan < 1) di atas backdrop aurora cyan/violet, radius kartu 24/field 18/chip pill, border lembut alpha, glow primary + highlight inset, tab pill kaca, nav pill kaca, field kaca |
| **Brutalist** | `brutalist` | Sudut keras radius 0 di semua komponen, border 3px hitam, shadow offset 4–6px tanpa blur, label uppercase bold, kertas krem + kuning, tab blok terisi, nav blok, field kotak (aktif ber-shadow offset), backdrop kertas + bar aksen |
| **Soft** | `soft` | Neumorphic: permukaan lavender-abu satu keluarga warna, button/chip/nav pill, kartu radius 28, tanpa border, shadow lembut dua arah (gelap kanan-bawah + terang kiri-atas), field/tab/nav aktif cekung shadow inset, backdrop wash pastel |
| **Terminal** | `terminal` | Mono di mana-mana + uppercase, kotak radius 0, hijau `#33FF66`/amber di hitam, tanpa shadow, tab kurung siku `[ LABEL ]`, nav bar kiri + prompt `>`, field kotak hijau label `> …`, backdrop scanline |
| **Minimal Light** | `minimal-light` | Permukaan terang putih/abu sangat muda, aksen biru, border hairline 1px, radius kecil 6–8, shadow hairline, field hanya garis bawah (underline), tab underline tipis 2px, nav bar kiri tipis, backdrop terang polos |

Mockup per style: `docs/screenshots/style-material3.png`,
`style-glass.png`, `style-brutalist.png`, `style-soft.png`,
`style-terminal.png`, `style-minimal-light.png` — **mockup PIL
dari token style, bukan tangkapan layar asli** (caption sama
tertulis di gambarnya; jendela GPUI asli perlu desktop).

Bagian di bawah mendokumentasikan token Material 3 (style
bawaan) sebagai acuan role warna; style lain memakai role yang
sama dengan palet + token strukturalnya sendiri.

## Token warna Material 3 (`pkg/ui/src/theme.rs`)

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
dipertahankan sebagai alias; komponen baru wajib memakai role
warna. `Theme` juga membawa `style_id` style aktif:
`Theme::for_style(id)`, `theme.style()` (kontrak), dan
`theme.tokens()` (token struktural).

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

## Komponen bersama (`pkg/ui/src/components.rs`)

Semua komponen interaktif mengembalikan `Stateful<Div>` ber-id;
pemanggil memasang `on_mouse_down(cx.listener(...))` sendiri.
Fungsi di sini men-dispatch ke kontrak style aktif; catatan M3
di tabel adalah wujudnya pada style Material 3 — style lain
mengubah bentuk/border/shadow/tab/nav/field sesuai katalog di
atas. Komponen kecil (switch/checkbox/divider/badge/snackbar/
dialog/section_title) mengikuti token style aktif.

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
| `empty_state(theme, icon, judul, detail)` | keadaan kosong panel | ikon + title-small + body-small, kartu low |
| `loading_state(theme, label)` | keadaan memuat | titik primary/secondary/tertiary + label |
| `error_banner(theme, id, pesan, retry)` | banner error + coba lagi | error-container, klik = retry pemanggil |
| `splitter(theme, id, vertical)` | pegangan drag panel | garis 8px + kursor resize |
| `scroll_area(id, max_h, child)` | kontainer scroll vertikal | overflow_y_scroll GPUI |
| `with_tooltip(el, theme, teks)` / `icon_button_tooltip` | tooltip GPUI asli | inverse-surface, label-medium |

Skala teks: `Theme::with_scale(font_size, zoom_percent)`
(v0.13.0) — `theme.text(style)`/`theme.line(style)`/
`theme.space(px)` mengalikan faktor skala; semua komponen dan
teks warisan root shell ikut zoom/font. Model edit teks murni
`pkg/ui/src/textedit.rs` (`TextCursor`: kursor/seleksi/clipboard
logika, Home/End/panah antar baris) dipakai editor.

## Pemakaian di aplikasi

- **Shell (app)**: akar jendela = backdrop style aktif,
  navigation rail (Semua/Koleksi/Env/Cookie/Riwayat/Settings,
  memfilter drawer) + drawer, tab request berikon + titik
  dirty, icon button tutup tab, tombol Tab tonal berikon plus,
  Settings outlined berikon, panel Settings kartu elevated +
  pemilih style tema (chip per style, switch live, tersimpan
  settings.yaml) + switch, status bar berikon bolt. Tema
  disalurkan ke semua fitur/tab dan diganti live lewat
  `set_theme` tiap view.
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
ini** — `main-window.png`/`editor-post.png` untuk Material 3 dan
`style-*.png` per style tema — bukan tangkapan layar asli;
jendela GPUI asli perlu desktop untuk diambil.
