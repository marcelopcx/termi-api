use crate::tipos::{AuthConfig, Entorno, Metodo, Paleta, ParKV, Peticion, RespuestaHttp, TipoBody};
use base64::Engine;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use std::time::{Duration, Instant};

pub fn interpolar(texto: &str, entorno: Option<&Entorno>) -> String {
    let Some(env) = entorno else {
        return texto.to_string();
    };
    let mut out = texto.to_string();
    for v in &env.variables {
        if v.activo && !v.clave.is_empty() {
            let pat = format!("{{{{{}}}}}", v.clave.trim());
            out = out.replace(&pat, &v.valor);
        }
    }
    out
}

pub fn construir_url_final(pet: &Peticion, entorno: Option<&Entorno>) -> String {
    let mut base = interpolar(pet.url.trim(), entorno);
    if !base.starts_with("http://") && !base.starts_with("https://") && !base.is_empty() {
        base = format!("https://{base}");
    }
    let mut query_parts: Vec<String> = Vec::new();
    for p in &pet.params {
        if p.activo && !p.clave.trim().is_empty() {
            let k = url_encode(&interpolar(p.clave.trim(), entorno));
            let v = url_encode(&interpolar(&p.valor, entorno));
            query_parts.push(format!("{k}={v}"));
        }
    }
    if let AuthConfig::ApiKey {
        clave,
        valor,
        en_header: false,
    } = &pet.auth
    {
        if !clave.trim().is_empty() {
            query_parts.push(format!(
                "{}={}",
                url_encode(&interpolar(clave.trim(), entorno)),
                url_encode(&interpolar(valor, entorno))
            ));
        }
    }
    if query_parts.is_empty() {
        base
    } else {
        let sep = if base.contains('?') { '&' } else { '?' };
        format!("{base}{sep}{}", query_parts.join("&"))
    }
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn ejecutar_peticion(pet: &Peticion, entorno: Option<&Entorno>) -> RespuestaHttp {
    let url = construir_url_final(pet, entorno);
    if url.trim().is_empty() {
        return RespuestaHttp {
            status: 0,
            status_texto: "URL vacía".into(),
            duracion_ms: 0,
            bytes: 0,
            headers: Vec::new(),
            cuerpo: String::new(),
            es_json: false,
            url_final: url,
            error: Some("Escribe una URL antes de enviar la petición.".into()),
        };
    }

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(12))
        .timeout_read(Duration::from_secs(30))
        .user_agent("termi-api/0.1")
        .build();

    let mut req = agent.request(pet.metodo.as_str(), &url);
    let mut tiene_ct = false;

    for h in &pet.headers {
        if h.activo && !h.clave.trim().is_empty() {
            let k = interpolar(h.clave.trim(), entorno);
            let v = interpolar(&h.valor, entorno);
            if k.eq_ignore_ascii_case("content-type") {
                tiene_ct = true;
            }
            req = req.set(&k, &v);
        }
    }

    match &pet.auth {
        AuthConfig::Ninguna => {}
        AuthConfig::Bearer { token } => {
            let t = interpolar(token.trim(), entorno);
            if !t.is_empty() {
                req = req.set("Authorization", &format!("Bearer {t}"));
            }
        }
        AuthConfig::Basic { usuario, clave } => {
            let u = interpolar(usuario, entorno);
            let c = interpolar(clave, entorno);
            let b64 = base64::engine::general_purpose::STANDARD.encode(format!("{u}:{c}"));
            req = req.set("Authorization", &format!("Basic {b64}"));
        }
        AuthConfig::ApiKey {
            clave,
            valor,
            en_header: true,
        } => {
            let k = interpolar(clave.trim(), entorno);
            let v = interpolar(valor, entorno);
            if !k.is_empty() {
                req = req.set(&k, &v);
            }
        }
        AuthConfig::ApiKey { en_header: false, .. } => {}
    }

    let cuerpo_env = interpolar(&pet.body, entorno);
    if !tiene_ct {
        match pet.body_tipo {
            TipoBody::Json => req = req.set("Content-Type", "application/json"),
            TipoBody::Texto => req = req.set("Content-Type", "text/plain; charset=utf-8"),
            TipoBody::Form => req = req.set("Content-Type", "application/x-www-form-urlencoded"),
            TipoBody::Ninguno => {}
        }
    }

    let inicio = Instant::now();
    let res = match pet.body_tipo {
        TipoBody::Ninguno => req.call(),
        _ => req.send_string(&cuerpo_env),
    };
    let duracion_ms = inicio.elapsed().as_millis() as u64;

    match res {
        Ok(resp) => procesar_respuesta(resp, duracion_ms, url),
        Err(ureq::Error::Status(_, resp)) => procesar_respuesta(resp, duracion_ms, url),
        Err(ureq::Error::Transport(t)) => RespuestaHttp {
            status: 0,
            status_texto: "Error de red".into(),
            duracion_ms,
            bytes: 0,
            headers: Vec::new(),
            cuerpo: String::new(),
            es_json: false,
            url_final: url,
            error: Some(format!("Error de conexión: {t}")),
        },
    }
}

fn procesar_respuesta(resp: ureq::Response, duracion_ms: u64, url_final: String) -> RespuestaHttp {
    let status = resp.status();
    let status_texto = resp.status_text().to_string();
    let mut headers: Vec<(String, String)> = resp
        .headers_names()
        .into_iter()
        .map(|k| {
            let v = resp.header(&k).unwrap_or("").to_string();
            (k, v)
        })
        .collect();
    headers.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

    let ct = resp.content_type().to_lowercase();
    let raw = resp.into_string().unwrap_or_default();
    let bytes = raw.len();

    let (cuerpo, es_json) = if ct.contains("json") || raw.trim_start().starts_with('{') || raw.trim_start().starts_with('[') {
        match serde_json::from_str::<serde_json::Value>(&raw) {
            Ok(v) => (
                serde_json::to_string_pretty(&v).unwrap_or(raw),
                true,
            ),
            Err(_) => (raw, false),
        }
    } else {
        (raw, false)
    };

    RespuestaHttp {
        status,
        status_texto,
        duracion_ms,
        bytes,
        headers,
        cuerpo,
        es_json,
        url_final,
        error: None,
    }
}

pub fn generar_curl(pet: &Peticion, entorno: Option<&Entorno>) -> String {
    let url = construir_url_final(pet, entorno);
    let mut partes = vec![format!("curl -X {} '{}'", pet.metodo.as_str(), url.replace('\'', "'\\''"))];

    let mut tiene_ct = false;
    for h in &pet.headers {
        if h.activo && !h.clave.trim().is_empty() {
            let k = interpolar(h.clave.trim(), entorno);
            let v = interpolar(&h.valor, entorno);
            if k.eq_ignore_ascii_case("content-type") {
                tiene_ct = true;
            }
            partes.push(format!("  -H '{}: {}'", k, v.replace('\'', "'\\''")));
        }
    }

    match &pet.auth {
        AuthConfig::Ninguna => {}
        AuthConfig::Bearer { token } => {
            let t = interpolar(token.trim(), entorno);
            if !t.is_empty() {
                partes.push(format!("  -H 'Authorization: Bearer {}'", t.replace('\'', "'\\''")));
            }
        }
        AuthConfig::Basic { usuario, clave } => {
            let u = interpolar(usuario, entorno);
            let c = interpolar(clave, entorno);
            partes.push(format!("  -u '{}:{}'", u.replace('\'', "'\\''"), c.replace('\'', "'\\''")));
        }
        AuthConfig::ApiKey { clave, valor, en_header: true } => {
            let k = interpolar(clave.trim(), entorno);
            let v = interpolar(valor, entorno);
            if !k.is_empty() {
                partes.push(format!("  -H '{}: {}'", k, v.replace('\'', "'\\''")));
            }
        }
        AuthConfig::ApiKey { en_header: false, .. } => {}
    }

    if pet.body_tipo != TipoBody::Ninguno {
        if !tiene_ct {
            let ct = match pet.body_tipo {
                TipoBody::Json => "application/json",
                TipoBody::Texto => "text/plain",
                TipoBody::Form => "application/x-www-form-urlencoded",
                TipoBody::Ninguno => "",
            };
            if !ct.is_empty() {
                partes.push(format!("  -H 'Content-Type: {ct}'"));
            }
        }
        let body = interpolar(&pet.body, entorno);
        if !body.trim().is_empty() {
            partes.push(format!("  -d '{}'", body.replace('\'', "'\\''")));
        }
    }

    partes.join(" \\\n")
}

pub fn importar_curl(comando: &str, proyecto: &str, coleccion: &str) -> Result<Peticion, String> {
    let tokens = split_shell_tokens(comando);
    if tokens.is_empty() {
        return Err("Comando cURL vacío".into());
    }
    let mut metodo: Option<Metodo> = None;
    let mut url = String::new();
    let mut headers = Vec::new();
    let mut auth = AuthConfig::Ninguna;
    let mut body = String::new();

    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].as_str();
        match t {
            "curl" => {}
            "-X" | "--request" if i + 1 < tokens.len() => {
                i += 1;
                metodo = Some(Metodo::desde_str(&tokens[i]));
            }
            "-H" | "--header" if i + 1 < tokens.len() => {
                i += 1;
                if let Some((k, v)) = tokens[i].split_once(':') {
                    let k = k.trim();
                    let v = v.trim();
                    if k.eq_ignore_ascii_case("authorization") {
                        if let Some(tok) = v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")) {
                            auth = AuthConfig::Bearer { token: tok.trim().into() };
                            i += 1;
                            continue;
                        }
                    }
                    headers.push(ParKV {
                        clave: k.into(),
                        valor: v.into(),
                        activo: true,
                    });
                }
            }
            "-d" | "--data" | "--data-raw" | "--data-binary" if i + 1 < tokens.len() => {
                i += 1;
                body = tokens[i].clone();
                if metodo.is_none() {
                    metodo = Some(Metodo::Post);
                }
            }
            "-u" | "--user" if i + 1 < tokens.len() => {
                i += 1;
                let (u, c) = tokens[i].split_once(':').unwrap_or((&tokens[i], ""));
                auth = AuthConfig::Basic {
                    usuario: u.into(),
                    clave: c.into(),
                };
            }
            s if s.starts_with("http://") || s.starts_with("https://") => {
                url = s.into();
            }
            _ => {}
        }
        i += 1;
    }

    if url.is_empty() {
        return Err("No se encontró ninguna URL http(s) en el comando cURL".into());
    }

    let body_tipo = if body.trim().is_empty() {
        TipoBody::Ninguno
    } else if body.trim_start().starts_with('{') || body.trim_start().starts_with('[') {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
            body = serde_json::to_string_pretty(&v).unwrap_or(body);
        }
        TipoBody::Json
    } else {
        TipoBody::Texto
    };

    let nombre = url
        .split('?')
        .next()
        .unwrap_or(&url)
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or("Importada cURL")
        .to_string();

    Ok(Peticion {
        id: format!("req_{}", crate::tipos::ahora_unix()),
        nombre,
        proyecto: proyecto.into(),
        coleccion: coleccion.into(),
        metodo: metodo.unwrap_or(Metodo::Get),
        url,
        params: Vec::new(),
        headers,
        auth,
        body_tipo,
        body,
        descripcion: "Importada desde cURL".into(),
        orden: 999,
        archivo: None,
    })
}

fn split_shell_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = s.chars().peekable();

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' {
                    if let Some(nx) = chars.next() {
                        cur.push(nx);
                    }
                } else {
                    cur.push(ch);
                }
            }
            None => match ch {
                '\'' | '"' => quote = Some(ch),
                '\\' => {
                    if let Some(nx) = chars.next() {
                        if nx != '\n' {
                            cur.push(nx);
                        }
                    }
                }
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(ch),
            },
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn importar_postman_json(contenido: &str) -> Result<Vec<Peticion>, String> {
    let root: serde_json::Value =
        serde_json::from_str(contenido).map_err(|e| format!("JSON inválido: {e}"))?;
    let col_nombre = root
        .get("info")
        .and_then(|i| i.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("Postman")
        .to_string();
    let mut out = Vec::new();
    if let Some(items) = root.get("item").and_then(|i| i.as_array()) {
        recolectar_postman(items, &col_nombre, &mut out);
    }
    if out.is_empty() {
        return Err("No se encontraron peticiones dentro del archivo de Postman".into());
    }
    Ok(out)
}

fn recolectar_postman(items: &[serde_json::Value], coleccion: &str, out: &mut Vec<Peticion>) {
    for item in items {
        if let Some(sub) = item.get("item").and_then(|v| v.as_array()) {
            let sub_col = item
                .get("name")
                .and_then(|v| v.as_str())
                .map(|n| format!("{coleccion}/{n}"))
                .unwrap_or_else(|| coleccion.to_string());
            recolectar_postman(sub, &sub_col, out);
            continue;
        }
        let Some(req) = item.get("request") else {
            continue;
        };
        let nombre = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Petición")
            .to_string();
        let metodo = Metodo::desde_str(
            req.get("method").and_then(|v| v.as_str()).unwrap_or("GET"),
        );
        let url = match req.get("url") {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Object(o)) => o
                .get("raw")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            _ => String::new(),
        };
        let mut headers = Vec::new();
        if let Some(hs) = req.get("header").and_then(|v| v.as_array()) {
            for h in hs {
                let k = h.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let v = h.get("value").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let dis = h.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false);
                if !k.is_empty() {
                    headers.push(ParKV {
                        clave: k,
                        valor: v,
                        activo: !dis,
                    });
                }
            }
        }
        let body = req
            .get("body")
            .and_then(|b| b.get("raw"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let body_tipo = if body.trim().is_empty() {
            TipoBody::Ninguno
        } else if body.trim_start().starts_with('{') || body.trim_start().starts_with('[') {
            TipoBody::Json
        } else {
            TipoBody::Texto
        };
        out.push(Peticion {
            id: format!("pm_{}_{}", crate::tipos::ahora_unix(), out.len()),
            nombre,
            proyecto: coleccion.split('/').next().unwrap_or("Postman").to_string(),
            coleccion: coleccion.to_string(),
            metodo,
            url,
            params: Vec::new(),
            headers,
            auth: AuthConfig::Ninguna,
            body_tipo,
            body,
            descripcion: String::new(),
            orden: out.len() as u32 + 1,
            archivo: None,
        });
    }
}

pub fn resaltar_json(texto: &str, p: &Paleta, filtro: &str) -> Vec<Line<'static>> {
    let f_low = filtro.to_lowercase();
    texto
        .lines()
        .enumerate()
        .map(|(idx, linea)| {
            let num = Span::styled(
                format!("{:>4} ", idx + 1),
                Style::default().fg(p.borde),
            );
            let mut spans = vec![num];
            let chars: Vec<char> = linea.chars().collect();
            let n = chars.len();
            let mut i = 0;

            let mut match_line = false;
            if !f_low.is_empty() && linea.to_lowercase().contains(&f_low) {
                match_line = true;
            }
            let bg_hi = if match_line { Some(p.sel) } else { None };

            while i < n {
                let c = chars[i];
                if c == '"' {
                    let start = i;
                    i += 1;
                    while i < n {
                        if chars[i] == '\\' && i + 1 < n {
                            i += 2;
                            continue;
                        }
                        if chars[i] == '"' {
                            i += 1;
                            break;
                        }
                        i += 1;
                    }
                    let tok: String = chars[start..i].iter().collect();
                    let mut j = i;
                    while j < n && chars[j].is_whitespace() {
                        j += 1;
                    }
                    let es_clave = j < n && chars[j] == ':';
                    let mut st = if es_clave {
                        Style::default().fg(p.azul).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(p.exito)
                    };
                    if let Some(bg) = bg_hi {
                        st = st.bg(bg);
                    }
                    spans.push(Span::styled(tok, st));
                    continue;
                }
                if c.is_ascii_digit() || (c == '-' && i + 1 < n && chars[i + 1].is_ascii_digit()) {
                    let start = i;
                    i += 1;
                    while i < n && (chars[i].is_ascii_digit() || matches!(chars[i], '.' | 'e' | 'E' | '+' | '-')) {
                        i += 1;
                    }
                    let tok: String = chars[start..i].iter().collect();
                    let mut st = Style::default().fg(p.aviso);
                    if let Some(bg) = bg_hi {
                        st = st.bg(bg);
                    }
                    spans.push(Span::styled(tok, st));
                    continue;
                }
                if linea[..].get(byte_pos(&chars, i)..).is_some() {
                    let rest: String = chars[i..].iter().take(5).collect();
                    if rest.starts_with("true") {
                        let mut st = Style::default().fg(p.morado).add_modifier(Modifier::BOLD);
                        if let Some(bg) = bg_hi { st = st.bg(bg); }
                        spans.push(Span::styled("true", st));
                        i += 4;
                        continue;
                    } else if rest.starts_with("false") {
                        let mut st = Style::default().fg(p.morado).add_modifier(Modifier::BOLD);
                        if let Some(bg) = bg_hi { st = st.bg(bg); }
                        spans.push(Span::styled("false", st));
                        i += 5;
                        continue;
                    } else if rest.starts_with("null") {
                        let mut st = Style::default().fg(p.peligro).add_modifier(Modifier::ITALIC);
                        if let Some(bg) = bg_hi { st = st.bg(bg); }
                        spans.push(Span::styled("null", st));
                        i += 4;
                        continue;
                    }
                }
                let mut st = match c {
                    '{' | '}' | '[' | ']' | ':' | ',' => Style::default().fg(p.tenue),
                    _ => Style::default().fg(p.texto),
                };
                if let Some(bg) = bg_hi {
                    st = st.bg(bg);
                }
                spans.push(Span::styled(c.to_string(), st));
                i += 1;
            }
            Line::from(spans)
        })
        .collect()
}

fn byte_pos(chars: &[char], idx: usize) -> usize {
    chars[..idx].iter().map(|c| c.len_utf8()).sum()
}
