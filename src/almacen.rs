use crate::tipos::{ahora_unix, cmd, AuthConfig, Entorno, Metodo, ParKV, Peticion, TipoBody};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub fn cargar_workspace(raiz: &Path) -> (Vec<String>, Vec<Peticion>, Vec<Entorno>) {
    let _ = fs::create_dir_all(raiz);
    let mut proyectos_set: BTreeSet<String> = BTreeSet::new();
    let mut peticiones = Vec::new();
    let mut entornos = Vec::new();

    // Detectar carpetas de primer nivel como proyectos
    if let Ok(entries) = fs::read_dir(raiz) {
        for e in entries.flatten() {
            let p = e.path();
            let nom = e.file_name().to_string_lossy().to_string();
            if nom.starts_with('.') || nom.eq_ignore_ascii_case("environments") {
                continue;
            }
            if p.is_dir() {
                proyectos_set.insert(nom);
            }
        }
    }

    recorrer(raiz, raiz, &mut peticiones, &mut entornos);

    for pet in &peticiones {
        if !pet.proyecto.is_empty() {
            proyectos_set.insert(pet.proyecto.clone());
        }
    }

    peticiones.sort_by(|a, b| {
        a.proyecto
            .to_lowercase()
            .cmp(&b.proyecto.to_lowercase())
            .then_with(|| a.coleccion.to_lowercase().cmp(&b.coleccion.to_lowercase()))
            .then_with(|| a.orden.cmp(&b.orden))
            .then_with(|| a.nombre.to_lowercase().cmp(&b.nombre.to_lowercase()))
    });

    if peticiones.is_empty() {
        let p = peticion_inicial(raiz, "General");
        let _ = guardar_peticion(raiz, &p);
        proyectos_set.insert(p.proyecto.clone());
        peticiones.push(p);
    }

    let proyectos: Vec<String> = proyectos_set.into_iter().collect();
    (proyectos, peticiones, entornos)
}

pub fn crear_proyecto(raiz: &Path, nombre: &str) -> Result<(String, Peticion, Entorno), String> {
    let limpio = nombre.trim().replace('/', "-");
    if limpio.is_empty() {
        return Err("El nombre del proyecto no puede estar vacío".into());
    }
    let dir_proy = raiz.join(&limpio);
    fs::create_dir_all(&dir_proy).map_err(|e| e.to_string())?;

    let oc_ruta = dir_proy.join("opencollection.yml");
    if !oc_ruta.exists() {
        let oc_txt = format!(
            "opencollection: 1.0.0\n\ninfo:\n  name: {limpio}\n\nrequest:\n  variables:\n    - name: baseUrl\n      value: http://localhost:3000\n    - name: authToken\n      value: \"\"\n"
        );
        let _ = fs::write(&oc_ruta, oc_txt);
    }

    let pet = Peticion {
        id: format!("req_{}", ahora_unix()),
        nombre: "Health Check".into(),
        proyecto: limpio.clone(),
        coleccion: "00 - General".into(),
        metodo: Metodo::Get,
        url: "{{baseUrl}}/health".into(),
        params: Vec::new(),
        headers: vec![ParKV {
            clave: "Accept".into(),
            valor: "application/json".into(),
            activo: true,
        }],
        auth: AuthConfig::Ninguna,
        body_tipo: TipoBody::Ninguno,
        body: String::new(),
        descripcion: String::new(),
        orden: 1,
        archivo: Some(dir_proy.join("00 - General").join("Health Check.yml")),
    };
    let _ = guardar_peticion(raiz, &pet);

    let env = Entorno {
        nombre: limpio.clone(),
        variables: vec![
            ParKV {
                clave: "baseUrl".into(),
                valor: "http://localhost:3000".into(),
                activo: true,
            },
            ParKV {
                clave: "authToken".into(),
                valor: String::new(),
                activo: true,
            },
        ],
    };

    Ok((limpio, pet, env))
}

fn recorrer(
    raiz: &Path,
    actual: &Path,
    out: &mut Vec<Peticion>,
    entornos: &mut Vec<Entorno>,
) {
    let Ok(entries) = fs::read_dir(actual) else {
        return;
    };
    let mut rutas: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    rutas.sort();

    for p in rutas {
        let nom = p
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        if nom.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            if nom.eq_ignore_ascii_case("environments") {
                cargar_entornos_carpeta(&p, entornos);
            } else {
                recorrer(raiz, &p, out, entornos);
            }
            continue;
        }

        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        if nom.eq_ignore_ascii_case("opencollection.yml")
            || nom.eq_ignore_ascii_case("opencollection.yaml")
        {
            if let Some(env) = parsear_opencollection_env(&p) {
                entornos.push(env);
            }
            continue;
        }
        if nom.eq_ignore_ascii_case("folder.yml") || nom.eq_ignore_ascii_case("folder.yaml") {
            continue;
        }

        if ext == "yml" || ext == "yaml" {
            if let Some(pet) = parsear_opencollection_peticion(raiz, &p) {
                out.push(pet);
            }
        } else if ext == "json" {
            if let Ok(txt) = fs::read_to_string(&p) {
                if let Ok(mut pet) = serde_json::from_str::<Peticion>(&txt) {
                    let (proy, col) = proyecto_y_coleccion(raiz, &p);
                    if pet.proyecto.trim().is_empty() {
                        pet.proyecto = proy;
                    }
                    if pet.coleccion.trim().is_empty() {
                        pet.coleccion = col;
                    }
                    pet.archivo = Some(p);
                    out.push(pet);
                }
            }
        }
    }
}

fn proyecto_y_coleccion(raiz: &Path, archivo: &Path) -> (String, String) {
    let Some(parent) = archivo.parent() else {
        return ("General".into(), "General".into());
    };
    let rel = parent.strip_prefix(raiz).unwrap_or(parent);
    let comps: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    match comps.len() {
        0 => ("General".into(), "General".into()),
        1 => (comps[0].clone(), "General".into()),
        _ => (comps[0].clone(), comps[1..].join(" / ")),
    }
}

fn cargar_entornos_carpeta(dir: &Path, out: &mut Vec<Entorno>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let ext = p
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if ext != "yml" && ext != "yaml" {
            continue;
        }
        let Ok(txt) = fs::read_to_string(&p) else {
            continue;
        };
        let Ok(val) = serde_yaml::from_str::<serde_yaml::Value>(&txt) else {
            continue;
        };
        let nombre = val
            .get("name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                p.file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Entorno".into())
            });
        let vars = extraer_variables_yaml(val.get("variables"));
        if !vars.is_empty() {
            out.push(Entorno {
                nombre,
                variables: vars,
            });
        }
    }
}

fn parsear_opencollection_env(ruta: &Path) -> Option<Entorno> {
    let txt = fs::read_to_string(ruta).ok()?;
    let val: serde_yaml::Value = serde_yaml::from_str(&txt).ok()?;
    let nombre = val
        .get("info")
        .and_then(|i| i.get("name"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            ruta.parent()
                .and_then(|d| d.file_name())
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Colección".into())
        });
    let vars = extraer_variables_yaml(val.get("request").and_then(|r| r.get("variables")));
    if vars.is_empty() {
        return None;
    }
    Some(Entorno {
        nombre,
        variables: vars,
    })
}

fn extraer_variables_yaml(node: Option<&serde_yaml::Value>) -> Vec<ParKV> {
    let mut out = Vec::new();
    let Some(seq) = node.and_then(|v| v.as_sequence()) else {
        return out;
    };
    for item in seq {
        let clave = item
            .get("name")
            .or_else(|| item.get("key"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if clave.is_empty() {
            continue;
        }
        let valor = yaml_a_string(item.get("value"));
        let disabled = item
            .get("disabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        out.push(ParKV {
            clave,
            valor,
            activo: !disabled,
        });
    }
    out
}

fn parsear_opencollection_peticion(raiz: &Path, ruta: &Path) -> Option<Peticion> {
    let txt = fs::read_to_string(ruta).ok()?;
    let val: serde_yaml::Value = serde_yaml::from_str(&txt).ok()?;
    let http = val.get("http")?;

    let nombre = val
        .get("info")
        .and_then(|i| i.get("name"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            ruta.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Petición".into())
        });
    let orden = val
        .get("info")
        .and_then(|i| i.get("seq"))
        .and_then(|s| s.as_u64())
        .unwrap_or(999) as u32;

    let metodo = Metodo::desde_str(
        http.get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET"),
    );
    let url = http
        .get("url")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut params = Vec::new();
    if let Some(seq) = http.get("params").and_then(|v| v.as_sequence()) {
        for it in seq {
            let tipo = it.get("type").and_then(|v| v.as_str()).unwrap_or("query");
            if tipo == "path" {
                continue;
            }
            let clave = it
                .get("name")
                .or_else(|| it.get("key"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !clave.is_empty() {
                params.push(ParKV {
                    clave,
                    valor: yaml_a_string(it.get("value")),
                    activo: !it.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false),
                });
            }
        }
    }

    let mut headers = Vec::new();
    let mut auth = AuthConfig::Ninguna;
    if let Some(seq) = http.get("headers").and_then(|v| v.as_sequence()) {
        for it in seq {
            let clave = it
                .get("name")
                .or_else(|| it.get("key"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !clave.is_empty() {
                headers.push(ParKV {
                    clave,
                    valor: yaml_a_string(it.get("value")),
                    activo: !it.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false),
                });
            }
        }
    }

    if let Some(a) = http.get("auth") {
        let tipo = a.get("type").and_then(|v| v.as_str()).unwrap_or("");
        match tipo {
            "bearer" => {
                auth = AuthConfig::Bearer {
                    token: yaml_a_string(a.get("token")),
                };
            }
            "basic" => {
                auth = AuthConfig::Basic {
                    usuario: yaml_a_string(a.get("username")),
                    clave: yaml_a_string(a.get("password")),
                };
            }
            "apikey" => {
                auth = AuthConfig::ApiKey {
                    clave: yaml_a_string(a.get("key")),
                    valor: yaml_a_string(a.get("value")),
                    en_header: a.get("placement").and_then(|v| v.as_str()) != Some("query"),
                };
            }
            _ => {}
        }
    }

    let (body_tipo, body) = if let Some(b) = http.get("body") {
        let bt = b.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let data = yaml_a_string(b.get("data"));
        match bt {
            "json" => (TipoBody::Json, data),
            "text" | "xml" => (TipoBody::Texto, data),
            "form-urlencoded" | "multipart-form" => (TipoBody::Form, data),
            _ if !data.trim().is_empty() => (TipoBody::Texto, data),
            _ => (TipoBody::Ninguno, String::new()),
        }
    } else {
        (TipoBody::Ninguno, String::new())
    };

    let (proyecto, coleccion) = proyecto_y_coleccion(raiz, ruta);

    Some(Peticion {
        id: format!("oc_{}", slug(&format!("{proyecto}_{coleccion}_{nombre}"))),
        nombre,
        proyecto,
        coleccion,
        metodo,
        url,
        params,
        headers,
        auth,
        body_tipo,
        body,
        descripcion: String::new(),
        orden,
        archivo: Some(ruta.to_path_buf()),
    })
}

fn yaml_a_string(v: Option<&serde_yaml::Value>) -> String {
    match v {
        Some(serde_yaml::Value::String(s)) => s.clone(),
        Some(serde_yaml::Value::Number(n)) => n.to_string(),
        Some(serde_yaml::Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub fn ruta_peticion(raiz: &Path, pet: &Peticion) -> PathBuf {
    if let Some(p) = &pet.archivo {
        return p.clone();
    }
    let proy = if pet.proyecto.trim().is_empty() {
        "General".to_string()
    } else {
        pet.proyecto.trim().replace('/', "-")
    };
    let col = if pet.coleccion.trim().is_empty() {
        "General".to_string()
    } else {
        pet.coleccion.trim().replace('/', "-")
    };
    let nom = slug(&pet.nombre);
    let nom = if nom.is_empty() { pet.id.clone() } else { nom };
    raiz.join(proy).join(col).join(format!("{nom}.yml"))
}

pub fn guardar_peticion(raiz: &Path, pet: &Peticion) -> Result<PathBuf, String> {
    let ruta = ruta_peticion(raiz, pet);
    if let Some(parent) = ruta.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let ext = ruta
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    if ext == "yml" || ext == "yaml" {
        guardar_opencollection_yml(&ruta, pet)?;
        return Ok(ruta);
    }
    let json = serde_json::to_string_pretty(pet).map_err(|e| e.to_string())?;
    fs::write(&ruta, json).map_err(|e| e.to_string())?;
    Ok(ruta)
}

fn guardar_opencollection_yml(ruta: &Path, pet: &Peticion) -> Result<(), String> {
    let mut doc = fs::read_to_string(ruta)
        .ok()
        .and_then(|t| serde_yaml::from_str::<serde_yaml::Value>(&t).ok())
        .unwrap_or_else(|| serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));

    let root = doc
        .as_mapping_mut()
        .ok_or_else(|| "YAML raíz inválido".to_string())?;

    let info_k = serde_yaml::Value::String("info".into());
    let info_entry = root
        .entry(info_k)
        .or_insert_with(|| serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));
    if let Some(m) = info_entry.as_mapping_mut() {
        m.insert("name".into(), pet.nombre.clone().into());
        m.insert("type".into(), "http".into());
    }

    let http_k = serde_yaml::Value::String("http".into());
    let http_entry = root
        .entry(http_k)
        .or_insert_with(|| serde_yaml::Value::Mapping(serde_yaml::Mapping::new()));
    if let Some(m) = http_entry.as_mapping_mut() {
        m.insert("method".into(), pet.metodo.as_str().into());
        m.insert("url".into(), pet.url.clone().into());

        if !pet.headers.is_empty() {
            let seq: Vec<serde_yaml::Value> = pet
                .headers
                .iter()
                .map(|h| {
                    let mut hm = serde_yaml::Mapping::new();
                    hm.insert("name".into(), h.clave.clone().into());
                    hm.insert("value".into(), h.valor.clone().into());
                    if !h.activo {
                        hm.insert("disabled".into(), true.into());
                    }
                    serde_yaml::Value::Mapping(hm)
                })
                .collect();
            m.insert("headers".into(), serde_yaml::Value::Sequence(seq));
        }

        if !pet.params.is_empty() {
            let seq: Vec<serde_yaml::Value> = pet
                .params
                .iter()
                .map(|p| {
                    let mut pm = serde_yaml::Mapping::new();
                    pm.insert("name".into(), p.clave.clone().into());
                    pm.insert("value".into(), p.valor.clone().into());
                    pm.insert("type".into(), "query".into());
                    if !p.activo {
                        pm.insert("disabled".into(), true.into());
                    }
                    serde_yaml::Value::Mapping(pm)
                })
                .collect();
            m.insert("params".into(), serde_yaml::Value::Sequence(seq));
        }

        if pet.body_tipo != TipoBody::Ninguno && !pet.body.trim().is_empty() {
            let mut bm = serde_yaml::Mapping::new();
            let bt = match pet.body_tipo {
                TipoBody::Json => "json",
                TipoBody::Form => "form-urlencoded",
                _ => "text",
            };
            bm.insert("type".into(), bt.into());
            bm.insert("data".into(), pet.body.clone().into());
            m.insert("body".into(), serde_yaml::Value::Mapping(bm));
        }
    }

    let out = serde_yaml::to_string(&doc).map_err(|e| e.to_string())?;
    fs::write(ruta, out).map_err(|e| e.to_string())
}

pub fn eliminar_peticion(raiz: &Path, pet: &Peticion) -> Result<(), String> {
    let ruta = ruta_peticion(raiz, pet);
    if !ruta.exists() {
        return Ok(());
    }
    if cfg!(target_os = "macos") {
        let st = cmd("/usr/bin/trash").arg(&ruta).status();
        if st.map(|s| s.success()).unwrap_or(false) {
            return Ok(());
        }
    } else {
        let st = cmd("gio").args(["trash"]).arg(&ruta).status();
        if st.map(|s| s.success()).unwrap_or(false) {
            return Ok(());
        }
    }
    fs::remove_file(&ruta).map_err(|e| e.to_string())
}

fn peticion_inicial(_raiz: &Path, proyecto: &str) -> Peticion {
    Peticion {
        id: format!("req_{}", ahora_unix()),
        nombre: "Listar publicaciones".into(),
        proyecto: proyecto.into(),
        coleccion: "00 - General".into(),
        metodo: Metodo::Get,
        url: "{{baseUrl}}/posts".into(),
        params: vec![ParKV {
            clave: "_limit".into(),
            valor: "5".into(),
            activo: true,
        }],
        headers: vec![ParKV {
            clave: "Accept".into(),
            valor: "application/json".into(),
            activo: true,
        }],
        auth: AuthConfig::Ninguna,
        body_tipo: TipoBody::Ninguno,
        body: String::new(),
        descripcion: "Petición de ejemplo lista para probar con s / F5".into(),
        orden: 1,
        archivo: None,
    }
}

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in s.trim().chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}
