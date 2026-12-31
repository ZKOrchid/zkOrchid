use serde_json::{Value, json};
use std::{fs, io::Write, path::Path};
use zkorchid::MODULES;

fn checked(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 60
        || !name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        Err("Use an alphanumeric package name with optional underscores.".into())
    } else {
        Ok(())
    }
}
fn digest(source: &str) -> String {
    blake2b_simd::Params::new()
        .hash_length(32)
        .hash(source.as_bytes())
        .to_hex()
        .to_string()
}
pub fn registry() -> Value {
    Value::Array(MODULES.iter().map(|(name,source)|json!({"name":name,"version":env!("CARGO_PKG_VERSION"),"blake2b":digest(source),"source":source})).collect())
}
pub fn read_module(file: &Path, name: &str) -> Result<String, String> {
    checked(name)?;
    let folder = file.parent().unwrap_or(Path::new("."));
    let local = folder.join(format!("{name}.zko"));
    if local.is_file() {
        if local.is_symlink() {
            return Err("Module symlinks are unsupported.".into());
        }
        let src = fs::read_to_string(local).map_err(|e| e.to_string())?;
        zkorchid::validate_module(&src)?;
        return Ok(src);
    }
    let package = folder.join("modules").join(format!("{name}.json"));
    let contents =
        fs::read(package).map_err(|_| format!("Missing {name}.zko or modules/{name}.json."))?;
    let data: Value = serde_json::from_slice(&contents).map_err(|_| "Invalid package file.")?;
    validate(&data, name)?;
    Ok(data["source"].as_str().unwrap().to_string())
}
fn validate(data: &Value, name: &str) -> Result<(), String> {
    checked(name)?;
    let src = data["source"].as_str().ok_or("No module source.")?;
    let version = data["version"].as_str().ok_or("No package version.")?;
    if version.split('.').count() != 3 || version.split('.').any(|x| x.parse::<u32>().is_err()) {
        return Err("Use a numeric major.minor.patch version.".into());
    }
    if data["name"] != name || data["blake2b"] != digest(src) {
        return Err("Incorrect package name or content digest.".into());
    }
    zkorchid::validate_module(src)
}
pub fn command(
    action: &str,
    args: &[String],
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match (action, args) {
        ("packages", []) => println!("{}", registry()),
        ("pack", [name, version, path]) => {
            let src = fs::read_to_string(path)?;
            let data = json!({"name":name,"version":version,"source":src,"blake2b":digest(&src)});
            validate(&data, name)?;
            println!("{data}")
        }
        ("add", [file]) => {
            let data: Value = serde_json::from_slice(&fs::read(file)?)?;
            let name = data["name"].as_str().ok_or("Missing package name.")?;
            validate(&data, name)?;
            if MODULES.iter().any(|(n, _)| *n == name) || Path::new(&format!("{name}.zko")).exists()
            {
                return Err("Package would shadow an existing module.".into());
            }
            let dir = Path::new("modules");
            if dir.is_symlink() {
                return Err("Use a local modules directory.".into());
            }
            fs::create_dir_all(dir)?;
            let mut output = fs::File::create_new(dir.join(format!("{name}.json")))?;
            writeln!(output, "{data}")?;
            println!("Installed {name} @ {}", data["version"])
        }
        ("remove", [name]) => {
            checked(name)?;
            let dir = Path::new("modules");
            if dir.is_symlink() {
                return Err("Use a local modules directory.".into());
            }
            fs::remove_file(dir.join(format!("{name}.json")))?;
        }
        _ => {
            return Err(
                "Usage: packages | pack NAME VERSION MODULE | add PACKAGE.json | remove NAME"
                    .into(),
            );
        }
    }
    Ok(())
}
