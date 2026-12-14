//! Translasi dasar script Postman `pm.*` -> Bruno `bru.*` saat
//! import collection Postman. Pemetaan tekstual terurut (yang
//! panjang dulu); yang tidak dikenal dibiarkan apa adanya dan
//! akan error jelas saat dijalankan. Tabel lengkap:
//! docs/SCRIPTING.md.

/// Terjemahkan satu script Postman menjadi script `bru.*`.
#[must_use]
pub fn translate_postman_script(script: &str) -> String {
    let mut out = script.to_string();
    // Bentuk khusus yang mengubah struktur panggilan dulu.
    let structural: [(&str, &str); 8] = [
        (
            "pm.response.to.have.status(",
            "expect(res.status).to.equal(",
        ),
        ("pm.response.to.have.header(", "expect(res.getHeader("),
        ("pm.response.json()", "res.body"),
        ("pm.response.text()", "res.bodyText"),
        ("pm.response.code", "res.status"),
        ("pm.response.responseTime", "res.responseTime"),
        ("pm.response.headers.get(", "res.getHeader("),
        ("pm.execution.setNextRequest(", "bru.setNextRequest("),
    ];
    for (from, to) in structural {
        out = out.replace(from, to);
    }
    let simple: [(&str, &str); 26] = [
        ("pm.environment.get(", "bru.getEnvVar("),
        ("pm.environment.set(", "bru.setEnvVar("),
        ("pm.environment.unset(", "bru.deleteEnvVar("),
        ("pm.collectionVariables.get(", "bru.getCollectionVar("),
        ("pm.collectionVariables.set(", "bru.setCollectionVar("),
        ("pm.collectionVariables.unset(", "bru.deleteCollectionVar("),
        ("pm.globals.get(", "bru.getGlobalVar("),
        ("pm.globals.set(", "bru.setGlobalVar("),
        ("pm.globals.unset(", "bru.deleteGlobalVar("),
        ("pm.variables.get(", "bru.getVar("),
        ("pm.variables.set(", "bru.setVar("),
        ("pm.variables.unset(", "bru.deleteVar("),
        ("pm.sendRequest(", "bru.sendRequest("),
        ("pm.cookies.get(", "bru.cookies.get("),
        ("pm.cookies.set(", "bru.cookies.set("),
        ("pm.cookies.delete(", "bru.cookies.delete("),
        ("pm.request.url", "req.url"),
        ("pm.request.method", "req.method"),
        ("pm.request.headers.get(", "req.getHeader("),
        ("pm.info.requestName", "req.name"),
        ("pm.test(", "test("),
        ("pm.expect(", "expect("),
        ("pm.response", "res"),
        ("pm.request", "req"),
        ("postman.setNextRequest(", "bru.setNextRequest("),
        ("postman.setEnvironmentVariable(", "bru.setEnvVar("),
    ];
    for (from, to) in simple {
        out = out.replace(from, to);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translasi_pm_ke_bru() {
        let pm = "pm.test('status', function () { pm.response.to.have.status(200); });\n\
                  const data = pm.response.json();\n\
                  pm.environment.set('token', data.token);\n\
                  pm.expect(pm.environment.get('token')).to.exist;\n\
                  pm.collectionVariables.set('id', 1);\n\
                  pm.globals.set('g', 2);\n\
                  pm.variables.set('v', 3);\n\
                  pm.execution.setNextRequest('Berikutnya');";
        let bru = translate_postman_script(pm);
        assert!(bru.contains("test('status'"), "{bru}");
        assert!(bru.contains("expect(res.status).to.equal(200)"), "{bru}");
        assert!(bru.contains("const data = res.body;"), "{bru}");
        assert!(bru.contains("bru.setEnvVar('token', data.token)"), "{bru}");
        assert!(
            bru.contains("expect(bru.getEnvVar('token')).to.exist"),
            "{bru}"
        );
        assert!(bru.contains("bru.setCollectionVar('id', 1)"), "{bru}");
        assert!(bru.contains("bru.setGlobalVar('g', 2)"), "{bru}");
        assert!(bru.contains("bru.setVar('v', 3)"), "{bru}");
        assert!(bru.contains("bru.setNextRequest('Berikutnya')"), "{bru}");
        assert!(!bru.contains("pm."), "{bru}");
    }
}
