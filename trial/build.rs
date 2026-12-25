//! Links the Jolt that `build-jolt.sh` built: `TRIAL_JOLT` names its variant, `single` by default.
fn main() {
    println!("cargo:rerun-if-env-changed=TRIAL_JOLT");
    let variant = std::env::var("TRIAL_JOLT").unwrap_or_else(|_| "single".into());
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let dir = format!("{root}/target/jolt/{variant}");
    println!("cargo:rerun-if-changed={dir}/libjolt_shim.a");
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-search=native={dir}/jolt");
    println!("cargo:rustc-link-lib=static=jolt_shim");
    println!("cargo:rustc-link-lib=static=Jolt");
    println!("cargo:rustc-link-lib=dylib=stdc++");
    println!("cargo:rustc-env=TRIAL_JOLT_VARIANT={variant}");
}
