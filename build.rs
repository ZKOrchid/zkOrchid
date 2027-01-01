use halo2_proofs::{pasta::EqAffine, poly::commitment::Params};
use std::{env, fs, path::PathBuf};

fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Generate deterministic public parameters locally with the pinned library.
    for k in 6..=11 {
        let mut data = Vec::new();
        Params::<EqAffine>::new(k).write(&mut data)?;
        fs::write(out.join(format!("params-{k}.bin")), data)?;
    }
    Ok(())
}
