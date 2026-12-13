// Prelude bru.* untuk mesin QuickJS nyawit-api.
// Satu-satunya jembatan ke host adalah __host(op, json) -> json,
// ditangkap di closure lalu dihapus dari global: script pengguna
// tidak bisa memanggilnya langsung. Tidak ada require/process/fs
// mentah; akses file/env (mode developer) hanya lewat bru.*.
(function () {
  const host = globalThis.__host;
  const boot = JSON.parse(globalThis.__boot);
  delete globalThis.__host;
  delete globalThis.__boot;

  function call(op, args) {
    const raw = host(op, JSON.stringify(args || {}));
    const parsed = JSON.parse(raw);
    if (parsed && parsed.__error) throw new Error(parsed.__error);
    return parsed;
  }
  function getter(op, name) {
    const result = call(op, { name: String(name) });
    return result && result.found ? result.value : undefined;
  }
  function stringifyValue(value) {
    if (value === undefined) return "undefined";
    if (typeof value === "string") return value;
    try { return JSON.stringify(value); } catch (e) { return String(value); }
  }
  function headersObject(list) {
    const out = {};
    (list || []).forEach(function (h) { out[h.name] = h.value; });
    return out;
  }
  function makeResponse(data) {
    if (!data) return null;
    let parsedBody = data.body;
    try { parsedBody = JSON.parse(data.body); } catch (e) { /* teks biasa */ }
    const res = {
      status: data.status,
      statusText: data.statusText || "",
      headers: headersObject(data.headers),
      body: parsedBody,
      bodyText: data.body,
      responseTime: data.responseTime,
      size: data.size,
      getStatus: function () { return res.status; },
      getBody: function () { return res.body; },
      getResponseTime: function () { return res.responseTime; },
      getHeader: function (name) {
        const wanted = String(name).toLowerCase();
        for (const key of Object.keys(res.headers)) {
          if (key.toLowerCase() === wanted) return res.headers[key];
        }
        return undefined;
      },
      getHeaders: function () { return res.headers; },
    };
    return res;
  }

  const reqData = boot.request || {};
  const req = {
    name: reqData.name || "",
    url: reqData.url || "",
    method: reqData.method || "GET",
    headers: headersObject(reqData.headers),
    body: reqData.body || "",
    getName: function () { return req.name; },
    getUrl: function () { return req.url; },
    setUrl: function (url) { req.url = String(url); },
    getMethod: function () { return req.method; },
    setMethod: function (method) { req.method = String(method).toUpperCase(); },
    getHeader: function (name) {
      const wanted = String(name).toLowerCase();
      for (const key of Object.keys(req.headers)) {
        if (key.toLowerCase() === wanted) return req.headers[key];
      }
      return undefined;
    },
    setHeader: function (name, value) { req.headers[String(name)] = String(value); },
    deleteHeader: function (name) {
      const wanted = String(name).toLowerCase();
      for (const key of Object.keys(req.headers)) {
        if (key.toLowerCase() === wanted) delete req.headers[key];
      }
    },
    getHeaders: function () { return req.headers; },
    getBody: function () { return req.body; },
    setBody: function (body) {
      req.body = typeof body === "string" ? body : JSON.stringify(body);
    },
  };

  const cookieJar = {
    getCookie: function (url, name, callback) {
      const value = getter("cookiesGet", name + "\n" + url);
      if (typeof callback === "function") callback(null, value);
      return value;
    },
    setCookie: function (url, name, value, callback) {
      call("cookiesSet", { url: String(url), name: String(name), value: String(value) });
      if (typeof callback === "function") callback(null);
    },
    deleteCookie: function (url, name, callback) {
      call("cookiesDelete", { url: String(url), name: String(name) });
      if (typeof callback === "function") callback(null);
    },
    getCookies: function (url, callback) {
      const list = call("cookiesList", { url: String(url) }).cookies;
      if (typeof callback === "function") callback(null, list);
      return list;
    },
  };

  const moduleCache = {};
  function requireLocal(path, fromDir) {
    const data = call("requireLocal", { path: String(path), from: fromDir || "" });
    if (moduleCache[data.path]) return moduleCache[data.path].exports;
    const module = { exports: {} };
    moduleCache[data.path] = module;
    const localRequire = function (child) { return requireLocal(child, data.dir); };
    const factory = new Function(
      "module", "exports", "require", "bru", "console",
      data.source + "\n//# sourceURL=" + data.path
    );
    factory(module, module.exports, localRequire, bru, consoleShim);
    return module.exports;
  }

  const bru = {
    getVar: function (name) { return getter("getVar", name); },
    setVar: function (name, value) { call("setVar", { name: String(name), value: stringifyValue(value) }); },
    deleteVar: function (name) { call("deleteVar", { name: String(name) }); },
    getEnvVar: function (name) { return getter("getEnvVar", name); },
    setEnvVar: function (name, value) { call("setEnvVar", { name: String(name), value: stringifyValue(value) }); },
    deleteEnvVar: function (name) { call("deleteEnvVar", { name: String(name) }); },
    getCollectionVar: function (name) { return getter("getCollectionVar", name); },
    setCollectionVar: function (name, value) { call("setCollectionVar", { name: String(name), value: stringifyValue(value) }); },
    deleteCollectionVar: function (name) { call("deleteCollectionVar", { name: String(name) }); },
    getFolderVar: function (name) { return getter("getFolderVar", name); },
    setFolderVar: function (name, value) { call("setFolderVar", { name: String(name), value: stringifyValue(value) }); },
    getWorkspaceVar: function (name) { return getter("getWorkspaceVar", name); },
    setWorkspaceVar: function (name, value) { call("setWorkspaceVar", { name: String(name), value: stringifyValue(value) }); },
    deleteWorkspaceVar: function (name) { call("deleteWorkspaceVar", { name: String(name) }); },
    getGlobalVar: function (name) { return getter("getGlobalVar", name); },
    setGlobalVar: function (name, value) { call("setGlobalVar", { name: String(name), value: stringifyValue(value) }); },
    deleteGlobalVar: function (name) { call("deleteGlobalVar", { name: String(name) }); },
    // Sinkron: mengembalikan response; callback (bila ada) dipanggil
    // sebelum kembali dengan (null, res) / (error).
    sendRequest: function (request, callback) {
      const normalized = typeof request === "string" ? { url: request } : (request || {});
      try {
        const data = call("sendRequest", {
          url: String(normalized.url || ""),
          method: String(normalized.method || "GET"),
          headers: normalized.headers || {},
          body: normalized.body !== undefined ? stringifyValue(normalized.body)
            : (normalized.data !== undefined ? stringifyValue(normalized.data) : ""),
        });
        const response = makeResponse(data.response);
        if (typeof callback === "function") callback(null, response);
        return response;
      } catch (error) {
        if (typeof callback === "function") { callback(error); return undefined; }
        throw error;
      }
    },
    runRequest: function (name) {
      const data = call("runRequest", { name: String(name) });
      return makeResponse(data.response);
    },
    sleep: function (ms) { call("sleep", { ms: Number(ms) || 0 }); },
    cookies: {
      jar: function () { return cookieJar; },
      get: function (url, name) { return cookieJar.getCookie(url, name); },
      set: function (url, name, value) { cookieJar.setCookie(url, name, value); },
      delete: function (url, name) { cookieJar.deleteCookie(url, name); },
    },
    oauth2: {
      getToken: function (key) { return getter("oauth2Token", key || ""); },
      getAccessToken: function (key) { return getter("oauth2Token", key || ""); },
    },
    getOAuth2Token: function (key) { return getter("oauth2Token", key || ""); },
    setNextRequest: function (name) { call("setNextRequest", { name: String(name) }); },
    skipRequest: function () { call("skipRequest", {}); },
    stopExecution: function () { call("stopExecution", {}); },
    visualize: function (html) { call("visualize", { html: String(html) }); },
    // Mode developer saja; host menolak di mode safe.
    getProcessEnv: function (name) { return getter("getProcessEnv", name); },
    cwd: function () { return call("cwd", {}).value; },
    fs: {
      readFile: function (path) { return call("fsRead", { path: String(path) }).value; },
      writeFile: function (path, content) {
        call("fsWrite", { path: String(path), content: String(content) });
      },
      exists: function (path) { return call("fsExists", { path: String(path) }).value; },
    },
    // External libs lokal (mode developer): muat file JS dari disk
    // sebagai modul CommonJS mini (module.exports / exports.x),
    // dengan cache per path ter-resolve. require di dalam modul
    // relatif terhadap folder modul itu.
    requireLocal: requireLocal,
    importLocal: requireLocal,
  };

  function log(level, args) {
    const text = Array.prototype.map.call(args, stringifyValue).join(" ");
    call("log", { level: level, text: text });
  }
  const consoleShim = {
    log: function () { log("log", arguments); },
    info: function () { log("info", arguments); },
    warn: function () { log("warn", arguments); },
    error: function () { log("error", arguments); },
    debug: function () { log("debug", arguments); },
  };

  // Test async: fn boleh async / mengembalikan Promise; hasil
  // dicatat saat promise selesai, host men-drain job QuickJS
  // sampai semua pending selesai atau timeout script.
  let pendingTests = 0;
  function recordTest(name, passed, detail) {
    call("test", { name: String(name), passed: passed, detail: detail || "" });
  }
  function test(name, fn) {
    try {
      const result = fn();
      if (result && typeof result.then === "function") {
        pendingTests += 1;
        result.then(
          function () { pendingTests -= 1; recordTest(name, true, ""); },
          function (error) {
            pendingTests -= 1;
            recordTest(name, false,
              error && error.message ? String(error.message) : String(error));
          }
        );
        return;
      }
      recordTest(name, true, "");
    } catch (error) {
      recordTest(name, false,
        error && error.message ? String(error.message) : String(error));
    }
  }

  function deepEqual(a, b) {
    if (a === b) return true;
    if (typeof a !== typeof b || a === null || b === null) return false;
    if (typeof a !== "object") return false;
    if (Array.isArray(a) !== Array.isArray(b)) return false;
    const keysA = Object.keys(a);
    const keysB = Object.keys(b);
    if (keysA.length !== keysB.length) return false;
    return keysA.every(function (key) { return deepEqual(a[key], b[key]); });
  }
  function show(value) {
    const text = stringifyValue(value);
    return text.length > 200 ? text.slice(0, 200) + "…" : text;
  }

  // Subset chai: expect(x).to.equal/eql/include/above/below/
  // true/false/exist/lengthOf/property/status + rantai .to/.be/.not.
  function makeExpect(actual, negated) {
    function check(condition, message) {
      if (negated ? condition : !condition) {
        throw new Error("expect " + show(actual) + (negated ? " not " : " ") + message);
      }
    }
    const api = {
      equal: function (expected) { check(actual === expected, "to equal " + show(expected)); return api; },
      eq: function (expected) { return api.equal(expected); },
      eql: function (expected) { check(deepEqual(actual, expected), "to deeply equal " + show(expected)); return api; },
      include: function (expected) {
        let condition = false;
        if (typeof actual === "string") condition = actual.indexOf(String(expected)) !== -1;
        else if (Array.isArray(actual)) condition = actual.indexOf(expected) !== -1;
        else if (actual && typeof actual === "object") {
          condition = Object.keys(expected || {}).every(function (key) {
            return deepEqual(actual[key], expected[key]);
          });
        }
        check(condition, "to include " + show(expected));
        return api;
      },
      above: function (n) { check(actual > n, "to be above " + n); return api; },
      below: function (n) { check(actual < n, "to be below " + n); return api; },
      least: function (n) { check(actual >= n, "to be at least " + n); return api; },
      most: function (n) { check(actual <= n, "to be at most " + n); return api; },
      lengthOf: function (n) {
        check(actual != null && actual.length === n, "to have length " + n);
        return api;
      },
      property: function (name, value) {
        const exists = actual != null && Object.prototype.hasOwnProperty.call(actual, name);
        check(exists, "to have property " + show(name));
        if (arguments.length > 1) {
          check(deepEqual(actual[name], value),
            "property " + show(name) + " to equal " + show(value));
        }
        return api;
      },
      status: function (code) {
        const actualStatus = actual && typeof actual === "object" && "status" in actual
          ? actual.status : actual;
        check(actualStatus === code, "to have status " + code);
        return api;
      },
      match: function (regex) { check(regex.test(String(actual)), "to match " + regex); return api; },
      oneOf: function (list) { check(list.indexOf(actual) !== -1, "to be one of " + show(list)); return api; },
      an: function (type) {
        const ok = type === "array" ? Array.isArray(actual) : typeof actual === type;
        check(ok, "to be an " + type);
        return api;
      },
      a: function (type) { return api.an(type); },
      keys: function () {
        const expected = Array.prototype.slice.call(arguments).flat();
        const actualKeys = actual ? Object.keys(actual) : [];
        check(expected.every(function (key) { return actualKeys.indexOf(key) !== -1; }),
          "to have keys " + show(expected));
        return api;
      },
    };
    api.includes = api.include;
    api.contain = api.include;
    api.contains = api.include;
    api.gt = api.above;
    api.lt = api.below;
    api.gte = api.least;
    api.lte = api.most;
    api.length = api.lengthOf;
    api.deep = { equal: api.eql };
    // Getter rantai + assertion properti (chai style).
    ["to", "be", "been", "is", "that", "which", "and", "has", "have", "with", "at", "of", "same"]
      .forEach(function (word) {
        Object.defineProperty(api, word, { get: function () { return api; } });
      });
    Object.defineProperty(api, "not", {
      get: function () { return makeExpect(actual, !negated); },
    });
    Object.defineProperty(api, "true", {
      get: function () { check(actual === true, "to be true"); return api; },
    });
    Object.defineProperty(api, "false", {
      get: function () { check(actual === false, "to be false"); return api; },
    });
    Object.defineProperty(api, "null", {
      get: function () { check(actual === null, "to be null"); return api; },
    });
    Object.defineProperty(api, "undefined", {
      get: function () { check(actual === undefined, "to be undefined"); return api; },
    });
    Object.defineProperty(api, "exist", {
      get: function () { check(actual !== null && actual !== undefined, "to exist"); return api; },
    });
    Object.defineProperty(api, "empty", {
      get: function () {
        const empty = actual == null || actual.length === 0 ||
          (typeof actual === "object" && Object.keys(actual).length === 0);
        check(empty, "to be empty");
        return api;
      },
    });
    Object.defineProperty(api, "ok", {
      get: function () { check(Boolean(actual), "to be ok"); return api; },
    });
    return api;
  }
  function expect(actual) { return makeExpect(actual, false); }

  globalThis.bru = bru;
  globalThis.req = req;
  globalThis.res = makeResponse(boot.response);
  globalThis.test = test;
  globalThis.expect = expect;
  globalThis.console = consoleShim;
  // Shim pm.* minimal untuk script Postman yang belum diterjemahkan.
  globalThis.pm = {
    environment: {
      get: bru.getEnvVar, set: bru.setEnvVar, unset: bru.deleteEnvVar,
    },
    collectionVariables: {
      get: bru.getCollectionVar, set: bru.setCollectionVar,
      unset: bru.deleteCollectionVar,
    },
    globals: { get: bru.getGlobalVar, set: bru.setGlobalVar, unset: bru.deleteGlobalVar },
    variables: { get: bru.getVar, set: bru.setVar, unset: bru.deleteVar },
    sendRequest: bru.sendRequest,
    test: test,
    expect: expect,
    response: globalThis.res,
    request: req,
  };
  // setTimeout/clearTimeout sederhana: callback diantre dan
  // dijalankan host saat drain (tanpa menunggu delay sungguhan,
  // urutan delay menaik) agar test async berbasis timer selesai.
  const timers = [];
  let timerSeq = 0;
  globalThis.setTimeout = function (fn, ms) {
    timerSeq += 1;
    timers.push({ id: timerSeq, ms: Number(ms) || 0, fn: fn });
    return timerSeq;
  };
  globalThis.clearTimeout = function (id) {
    const index = timers.findIndex(function (t) { return t.id === id; });
    if (index !== -1) timers.splice(index, 1);
  };
  globalThis.__runTimers = function () {
    if (timers.length === 0) return 0;
    timers.sort(function (a, b) { return a.ms - b.ms; });
    const due = timers.splice(0, timers.length);
    due.forEach(function (t) { t.fn(); });
    return due.length;
  };
  globalThis.__pendingTests = function () { return pendingTests; };
  globalThis.__scriptError = "";
  globalThis.__finish = function () {
    return JSON.stringify({
      url: req.url, method: req.method, headers: req.headers, body: req.body,
    });
  };
})();
