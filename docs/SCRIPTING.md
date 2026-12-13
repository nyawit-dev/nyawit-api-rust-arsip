# Scripting `bru.*` (paritas Bruno)

Script JavaScript dijalankan mesin QuickJS (`rquickjs`) di
`core/src/service/scripting/`, di balik contract `ScriptEngine`
domain. Script ada di tiga tempat per request (tab editor
Script/Tests), dan bisa diwarisi dari collection/folder.

## Fase & urutan inheritance

| Fase | Urutan |
|---|---|
| Pre-request | collection → folder → request, lalu substitusi variabel |
| Post-response | request → folder → collection |
| Assertions no-code | request → folder → collection |
| Tests | request → folder → collection |

Pre-request berjalan **sebelum** substitusi `{{variabel}}`, jadi
`bru.setVar('token', ...)` di pre-request langsung terpakai di
URL/header/body request yang sama. `req.url` di pre-request masih
berisi template; `req.setUrl/setMethod/setHeader/setBody` mengubah
request sebelum dikirim.

Field model: `pre_request_script`, `post_response_script`,
`tests_script`, `assertions` di request, folder, dan collection.
Request menunjuk foldernya lewat `folder: "NamaFolder"`;
collection menyimpan `folders: [...]` + `variables: [...]`.

## Sandbox: safe (default) vs developer

Settings → *Script mode* (GUI) atau `--script-mode safe|developer`
(CLI). Batas selalu berlaku: timeout per script
(`script_timeout_secs`, default 10 detik, interrupt QuickJS),
memori 32 MB, stack 512 KB.

- **Safe**: script hanya memakai API `bru.*` di bawah. Tidak ada
  `require`, `process`, akses file, atau jaringan mentah.
- **Developer**: tambahan akses file/env proses **hanya lewat
  `bru.*`**: `bru.getProcessEnv(nama)`, `bru.cwd()`,
  `bru.fs.readFile(path)`, `bru.fs.writeFile(path, isi)`,
  `bru.fs.exists(path)` (path relatif terhadap cwd collection),
  dan library lokal `bru.requireLocal(path)` /
  `bru.importLocal(path)`: memuat file JS dari disk sebagai
  modul CommonJS mini (`module.exports`/`exports.x`, `require`
  relatif folder modul, cache per path; resolusi path persis,
  `+.js`, `/index.js`). Tetap tidak ada `require`/`process`
  mentah di script utama — ini beda sadar dari Bruno yang
  membuka Node API penuh di developer mode.

## API `bru.*`

Variabel (nilai selalu string; `setVar` meng-stringify objek):

```js
bru.getVar/setVar/deleteVar            // runtime, presedensi tertinggi
bru.getEnvVar/setEnvVar/deleteEnvVar   // environment aktif
bru.getCollectionVar/setCollectionVar/deleteCollectionVar
bru.getFolderVar/setFolderVar          // folder request ini
bru.getWorkspaceVar/setWorkspaceVar/deleteWorkspaceVar // workspace aktif
bru.getGlobalVar/setGlobalVar/deleteGlobalVar
```

Request & runner:

```js
const res2 = bru.sendRequest({ url, method, headers, body }); // sinkron
bru.sendRequest(url, (err, res) => { /* dipanggil sebelum kembali */ });
const r = bru.runRequest('Nama Request');  // hanya di collection run, maks bersarang 5
bru.sleep(500);
bru.setNextRequest('Nama Request');  // runner melompat
bru.skipRequest();                   // request ini tidak dikirim
bru.stopExecution();                 // runner berhenti sesudah request ini
bru.visualize('<h1>…</h1>');         // tab Preview response (GUI)
```

Cookie & OAuth2:

```js
bru.cookies.get(url, nama); bru.cookies.set(url, nama, nilai);
bru.cookies.delete(url, nama);
bru.cookies.jar().getCookies(url);   // + getCookie/setCookie/deleteCookie
bru.oauth2.getToken();               // token store; argumen kunci opsional
bru.getOAuth2Token(kunci);
```

`console.log/info/warn/error` ditangkap ke log script (tab Tests
GUI / cetakan CLI), dengan nilai secret dimask.

## `req.*` dan `res.*`

```js
req.name, req.url, req.method, req.headers, req.body
req.getUrl/setUrl, getMethod/setMethod, getHeader/setHeader/deleteHeader,
req.getBody/setBody

res.status, res.headers, res.body      // body JSON ter-parse bila valid
res.bodyText, res.responseTime, res.size
res.getStatus(), res.getBody(), res.getHeader(nama), res.getResponseTime()
```

## `test` + `expect` (subset chai)

```js
test('status ok', () => {
  expect(res.status).to.equal(200);
  expect(res).to.have.status(200);
  expect(res.body.data).to.have.property('id', 7);
  expect(res.body.items).to.have.lengthOf(2);
  expect(res.body.nama).to.include('sawit');
  expect(res.responseTime).to.be.below(1000);
  expect(bru.getEnvVar('token')).to.exist;
  expect(true).to.be.true;
});
```

Didukung: `equal/eq`, `eql`/`deep.equal`, `include(s)/contain(s)`,
`above/gt`, `below/lt`, `at.least/gte`, `at.most/lte`,
`lengthOf/length`, `property(nama[, nilai])`, `status(kode)`,
`match(regex)`, `oneOf(list)`, `a/an(tipe)`, `keys(...)`,
properti `true/false/null/undefined/exist/empty/ok`, rantai
`.to/.be/.is/.that/.and/.has/.have/.with/.at/.of/.same`, dan
`.not`. Test async (mengembalikan Promise) ditolak — script
sinkron. Hasil test tampil di tab Tests response; CLI keluar
non-nol bila ada test/assertion gagal atau error script.

## Assertions no-code

Tab Assertions editor, satu per baris (juga `--assert` CLI):

```text
status == 200
body contains sawit
json data.user.id == 7
json data.user.id exists
header Content-Type contains json
header X-App == nyawit
time < 1000
```

## Scope variabel, dynamic, prompt, secret

Presedensi (tertinggi dulu): **runtime > folder > collection >
environment > global > dynamic**.

Dynamic variable (nilai baru di tiap kemunculan):
`{{$randomUUID}}`, `{{$guid}}`, `{{$randomInt}}` (0–1000),
`{{$randomIP}}`, `{{$isoTimestamp}}`, `{{$timestamp}}`,
`{{$randomString}}`.

Prompt variable `{{?nama}}`: CLI menanya di stdin sekali per nama
(atau `--prompt nama=nilai`); GUI mengambil dari Settings →
*Prompt variable* (satu `nama=nilai` per baris). Nilai yang sudah
ada di scope menang atas prompt.

Secret: variabel environment bertanda `!kunci=nilai` di editor
environment, variabel collection/global `"secret": true`, atau
`--global-var '!kunci=nilai'`. Nilainya dimask (`••••••`) di log
script, hasil test, dan UI; nilai asli hanya tampil di editor
milik pengguna sendiri.

## CLI

```bash
cli run examples/scripting-collection.json --env env.json --prompt id=42
cli send GET https://a.b/data --env env.json --var token=abc \
  --pre-script "bru.setVar('x', 1)" \
  --tests-script @tests.js --assert 'status == 200'
cli run collection.json --script-mode developer --script-timeout 5
```

## Import Postman: translasi `pm.*` → `bru.*`

Event `prerequest`/`test` di collection/folder/request Postman
diimpor dan diterjemahkan tekstual (yang panjang dulu):

| Postman | Hasil |
|---|---|
| `pm.environment.get/set/unset` | `bru.getEnvVar/setEnvVar/deleteEnvVar` |
| `pm.collectionVariables.*` | `bru.*CollectionVar` |
| `pm.globals.*` | `bru.*GlobalVar` |
| `pm.variables.*` | `bru.getVar/setVar/deleteVar` |
| `pm.test` / `pm.expect` | `test` / `expect` |
| `pm.response.to.have.status(n)` | `expect(res.status).to.equal(n)` |
| `pm.response.json()` / `.text()` | `res.body` / `res.bodyText` |
| `pm.response.code` / `.responseTime` | `res.status` / `res.responseTime` |
| `pm.response.headers.get(` | `res.getHeader(` |
| `pm.request.url/method/headers.get` | `req.url/method/getHeader` |
| `pm.sendRequest` | `bru.sendRequest` |
| `pm.execution.setNextRequest` | `bru.setNextRequest` |
| `pm.cookies.get/set/delete` | `bru.cookies.*` |
| `pm.info.requestName` | `req.name` |

Yang tidak dikenal dibiarkan apa adanya (shim `pm.*` minimal juga
tersedia saat runtime). Export Postman menulis script apa adanya
sebagai event (translasi balik ke `pm.*` tidak dilakukan).
Variabel collection Postman (`variable`, termasuk `type: secret`)
ikut terimpor.

## Batas yang disadari

- Test async didukung sejak v0.13.0: `test(name, async () =>
  {...})`, top-level `await`, dan `setTimeout`/`clearTimeout`
  antrean (callback jalan urut delay tanpa menunggu sungguhan;
  promise yang menggantung = error jelas). Library eksternal
  hanya lokal via `bru.requireLocal` (developer); paket npm/
  `require` mentah tidak didukung.
- `bru.visualize` HTML ditampilkan sebagai teks di tab Preview
  (GPUI tanpa webview); render HTML penuh menyusul batch
  response pane.
- Script collection/folder diedit lewat file collection JSON /
  import Postman; editor GUI khusus collection menyusul batch
  collections.
