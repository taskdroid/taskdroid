//! Platform TLS trust-store initialization.

use std::sync::{Mutex, PoisonError};

/// How HTTPS trust is set up in this process, decided on the first call to
/// [`configure`].
#[derive(Debug)]
enum Mode {
    /// Not Android, or `SSL_CERT_FILE`/`SSL_CERT_DIR` came from outside the
    /// app: nothing for us to manage.
    Unmanaged,
    /// `SSL_CERT_FILE` points at a bundle we wrote. Rewriting that file
    /// changes trust for every HTTPS client built afterwards.
    #[cfg(target_os = "android")]
    Bundle(std::path::PathBuf),
    /// The bundle could not be written and `SSL_CERT_DIR` points at the
    /// system store. User CAs cannot be added until the app restarts.
    #[cfg(target_os = "android")]
    SystemOnly,
}

static MODE: Mutex<Option<Mode>> = Mutex::new(None);

/// Prepares the native certificate store used for HTTPS.
///
/// TaskChampion's sync client and the server test both use reqwest, which
/// loads root certificates through `rustls-native-certs` each time a client
/// is built, and each sync builds a new client. On Android that crate only
/// knows about the Termux CA bundle, so we hand it a bundle built from
/// Android's own trust store via `SSL_CERT_FILE`.
///
/// `trust_user_certs` controls whether CAs installed through Android Settings
/// are added to the bundle. The first call sets the environment variable and
/// must run before any HTTPS request; later calls rewrite the bundle in place,
/// so a change applies to the next sync without restarting the app.
/// Returns `true` if the setting was applied (or is unmanaged off Android),
/// or `false` on Android if the CA bundle could not be created or rewritten.
pub(crate) fn configure(trust_user_certs: bool) -> bool {
    let mut mode = MODE.lock().unwrap_or_else(PoisonError::into_inner);
    match mode.as_ref() {
        None => {
            let (next, applied) = init(trust_user_certs);
            *mode = Some(next);
            applied
        }
        Some(current) => reconfigure(current, trust_user_certs),
    }
}

/// Applies the default (system CAs only) if the app did not configure TLS.
pub(crate) fn ensure_init() {
    let mut mode = MODE.lock().unwrap_or_else(PoisonError::into_inner);
    if mode.is_none() {
        let (next, _) = init(false);
        *mode = Some(next);
    }
}

fn init(trust_user_certs: bool) -> (Mode, bool) {
    #[cfg(target_os = "android")]
    return android::init(trust_user_certs);
    #[cfg(not(target_os = "android"))]
    {
        let _ = trust_user_certs;
        (Mode::Unmanaged, true)
    }
}

#[cfg_attr(not(target_os = "android"), allow(unused_variables))]
fn reconfigure(mode: &Mode, trust_user_certs: bool) -> bool {
    match mode {
        Mode::Unmanaged => {
            #[cfg(target_os = "android")]
            {
                tracing::warn!(
                    trust_user_certs,
                    "TLS: trust store is unmanaged; trust change not applied"
                );
                false
            }
            #[cfg(not(target_os = "android"))]
            true
        }
        #[cfg(target_os = "android")]
        Mode::Bundle(path) => android::rebuild(path, trust_user_certs),
        #[cfg(target_os = "android")]
        Mode::SystemOnly => {
            tracing::warn!(
                trust_user_certs,
                "TLS: CA bundle unavailable; trust change applies after restart"
            );
            false
        }
    }
}

#[cfg(target_os = "android")]
mod android {
    use super::Mode;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use tracing::{info, warn};

    const SYSTEM_DIRS: &[&str] = &[
        // Android 14+ (Conscrypt APEX)
        "/apex/com.android.conscrypt/cacerts",
        // Android 13 and older
        "/system/etc/security/cacerts",
    ];

    /// Android encodes the user id in the uid: `uid = user_id * 100000 + app_id`.
    const PER_USER_RANGE: u32 = 100_000;

    pub(super) fn init(trust_user_certs: bool) -> (Mode, bool) {
        if ["SSL_CERT_FILE", "SSL_CERT_DIR"]
            .iter()
            .any(|var| std::env::var_os(var).is_some_and(|value| !value.is_empty()))
        {
            info!("TLS: using preconfigured SSL_CERT_FILE/SSL_CERT_DIR");
            return (Mode::Unmanaged, false);
        }

        let Some(user_id) = user_id() else {
            warn!("TLS: cannot determine uid; using system CAs only");
            return (set_cert_dir(system_dir()), false);
        };

        let bundle = load(user_id, trust_user_certs);
        if bundle.system + bundle.user == 0 {
            warn!("TLS: no Android CA certificates found; HTTPS sync will fail");
            return (Mode::Unmanaged, false);
        }

        match bundle_path(user_id)
            .and_then(|path| super::write_atomically(&path, &bundle.pem).map(|()| path))
        {
            Ok(path) => {
                set_env("SSL_CERT_FILE", &path);
                (Mode::Bundle(path), true)
            }
            Err(e) => {
                // TLS trusts nothing if the bundle is unreadable, so fall back
                // to the system store alone to keep public CAs working.
                warn!("TLS: cannot write CA bundle ({e}); using system CAs only");
                (set_cert_dir(system_dir()), false)
            }
        }
    }

    /// Rebuilds the bundle at `path`, which `SSL_CERT_FILE` already points
    /// at. The environment is left alone: changing it while a sync may be
    /// reading it is unsound.
    pub(super) fn rebuild(path: &Path, trust_user_certs: bool) -> bool {
        let Some(user_id) = user_id() else {
            warn!("TLS: cannot determine uid; keeping the old bundle");
            return false;
        };
        let bundle = load(user_id, trust_user_certs);
        if bundle.system + bundle.user == 0 {
            warn!("TLS: no Android CA certificates found; keeping the old bundle");
            return false;
        }
        if let Err(e) = super::write_atomically(path, &bundle.pem) {
            warn!("TLS: cannot rewrite CA bundle ({e}); keeping the old one");
            return false;
        }
        true
    }

    fn system_dir() -> Option<&'static Path> {
        SYSTEM_DIRS.iter().map(Path::new).find(|dir| dir.is_dir())
    }

    fn user_id() -> Option<u32> {
        std::fs::metadata("/proc/self")
            .map(|meta| meta.uid() / PER_USER_RANGE)
            .ok()
    }

    fn load(user_id: u32, trust_user_certs: bool) -> super::Bundle {
        let user_dir = PathBuf::from(format!("/data/misc/user/{user_id}"));
        let bundle = super::build_bundle(
            system_dir(),
            &user_dir.join("cacerts-added"),
            &user_dir.join("cacerts-removed"),
            trust_user_certs,
        );
        info!(
            system = bundle.system,
            user = bundle.user,
            disabled = bundle.disabled,
            trust_user_certs,
            "TLS: loaded Android trust store"
        );
        bundle
    }

    /// Where the bundle lives: the app's private `no_backup` directory.
    ///
    /// `cache` is avoided because the system may clear it while the app runs,
    /// before the first sync reads the bundle.
    fn bundle_path(user_id: u32) -> std::io::Result<PathBuf> {
        let cmdline = std::fs::read("/proc/self/cmdline")?;
        // The main process is named after the package; secondary processes
        // append `:name`.
        let process = cmdline.split(|&b| b == 0).next().unwrap_or_default();
        let package = String::from_utf8_lossy(process);
        let package = package.split(':').next().unwrap_or_default();
        if package.is_empty() || package.contains('/') {
            return Err(std::io::Error::other(format!(
                "unexpected process name {package:?}"
            )));
        }

        let dir = PathBuf::from(format!("/data/user/{user_id}/{package}/no_backup"));
        std::fs::create_dir_all(&dir)?;
        Ok(dir.join("ca-bundle.pem"))
    }

    fn set_cert_dir(system_dir: Option<&Path>) -> Mode {
        if let Some(dir) = system_dir {
            set_env("SSL_CERT_DIR", dir);
        }
        Mode::SystemOnly
    }

    fn set_env(var: &str, value: &Path) {
        info!("TLS: {var}={}", value.display());
        // SAFETY: `set_var` is unsound if another thread reads or writes the
        // environment concurrently. The Flutter/Dart threads already running
        // in this process do not touch it, and only the first call to
        // `configure` gets here, before any HTTPS request can read it.
        unsafe {
            std::env::set_var(var, value);
        }
    }
}

/// Replaces `path` with `pem` through a rename, so a TLS client loading the
/// bundle concurrently sees the old file or the new one, never half of one,
/// and confirms it reads back whole.
#[cfg(any(target_os = "android", test))]
fn write_atomically(path: &std::path::Path, pem: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("pem.tmp");
    let result = (|| {
        std::fs::write(&tmp, pem)?;
        if std::fs::read(&tmp)?.len() != pem.len() {
            return Err(std::io::Error::other("CA bundle read back incomplete"));
        }
        std::fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// A PEM bundle assembled from Android's certificate directories.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Default)]
struct Bundle {
    pem: String,
    system: usize,
    user: usize,
    disabled: usize,
}

/// Merges the system CAs (minus those the user disabled) with user-installed
/// CAs when `include_user_certs` is set, matching how Android's
/// `TrustedCertificateStore` resolves trust.
///
/// Missing or unreadable directories and files are skipped so one bad entry
/// cannot empty the whole store.
#[cfg(any(target_os = "android", test))]
fn build_bundle(
    system_dir: Option<&std::path::Path>,
    added_dir: &std::path::Path,
    removed_dir: &std::path::Path,
    include_user_certs: bool,
) -> Bundle {
    use tracing::warn;

    let mut bundle = Bundle::default();

    if let Some(system_dir) = system_dir {
        for path in cert_files(system_dir) {
            // Android marks a system CA as disabled by placing a file with the
            // same name in `cacerts-removed`.
            if path
                .file_name()
                .is_some_and(|name| removed_dir.join(name).exists())
            {
                bundle.disabled += 1;
                continue;
            }
            if append_cert(&mut bundle.pem, &path) {
                bundle.system += 1;
            }
        }
    }

    if include_user_certs {
        for path in cert_files(added_dir) {
            if append_cert(&mut bundle.pem, &path) {
                bundle.user += 1;
            }
        }
    }

    if bundle.system == 0 && system_dir.is_some() {
        warn!("TLS: no system CA certificates could be read");
    }
    bundle
}

/// Lists the `HHHHHHHH.N` certificate files in `dir`, or nothing if it is unreadable.
#[cfg(any(target_os = "android", test))]
fn cert_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(is_hash_file_name)
        })
        .collect();
    files.sort();
    files
}

/// Matches OpenSSL's `c_rehash` naming, which Android also uses: 8 hex digits, `.`, a digit.
#[cfg(any(target_os = "android", test))]
fn is_hash_file_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() == 10
        && bytes[..8].iter().all(u8::is_ascii_hexdigit)
        && bytes[8] == b'.'
        && bytes[9].is_ascii_digit()
}

/// Appends the certificate at `path` to `pem`, converting DER to PEM.
///
/// System CAs are stored as PEM (followed by a text dump, which PEM parsers
/// skip); user-installed CAs are stored as raw DER.
#[cfg(any(target_os = "android", test))]
fn append_cert(pem: &mut String, path: &std::path::Path) -> bool {
    use base64::Engine;

    let bytes = match std::fs::read(path) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        Ok(_) => return false,
        Err(e) => {
            tracing::warn!("TLS: skipping {}: {e}", path.display());
            return false;
        }
    };

    if bytes.starts_with(b"-----BEGIN") {
        pem.push_str(&String::from_utf8_lossy(&bytes));
    } else {
        let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
        pem.push_str("-----BEGIN CERTIFICATE-----\n");
        for line in encoded.as_bytes().chunks(64) {
            // base64 output is ASCII
            pem.push_str(std::str::from_utf8(line).unwrap_or_default());
            pem.push('\n');
        }
        pem.push_str("-----END CERTIFICATE-----");
    }
    if !pem.ends_with('\n') {
        pem.push('\n');
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(label: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "taskdroid-tls-{label}-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn dir(&self, name: &str) -> PathBuf {
            let dir = self.0.join(name);
            fs::create_dir_all(&dir).unwrap();
            dir
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const PEM_A: &str = "-----BEGIN CERTIFICATE-----\nQUFBQQ==\n-----END CERTIFICATE-----\nCertificate:\n    Data: ...\n";
    const PEM_B: &str = "-----BEGIN CERTIFICATE-----\nQkJCQg==\n-----END CERTIFICATE-----";

    #[test]
    fn rewriting_the_bundle_replaces_it_in_place() {
        let tmp = TempDir::new("rewrite");
        let path = tmp.0.join("ca-bundle.pem");

        write_atomically(&path, PEM_A).unwrap();
        write_atomically(&path, PEM_B).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), PEM_B);
        assert!(!tmp.0.join("ca-bundle.pem.tmp").exists());
    }

    #[test]
    fn configure_can_be_called_again() {
        // Off Android trust is unmanaged; the point is that a second call
        // (the settings toggle) is accepted rather than ignored or panicking.
        assert!(configure(false));
        assert!(configure(true));
        ensure_init();
        assert!(MODE.lock().unwrap().is_some());
    }

    #[test]
    fn hash_file_names() {
        assert!(is_hash_file_name("01419da9.0"));
        assert!(is_hash_file_name("ABCDEF00.9"));
        assert!(!is_hash_file_name("01419da9.a"));
        assert!(!is_hash_file_name("01419da9"));
        assert!(!is_hash_file_name("cert.pem"));
        assert!(!is_hash_file_name("01419da9.10"));
    }

    #[test]
    fn merges_system_and_user_certs() {
        let tmp = TempDir::new("merge");
        let system = tmp.dir("system");
        let added = tmp.dir("added");
        fs::write(system.join("aaaaaaaa.0"), PEM_A).unwrap();
        fs::write(system.join("bbbbbbbb.0"), PEM_B).unwrap();
        fs::write(system.join("README"), "not a cert").unwrap();
        fs::write(added.join("cccccccc.0"), [0x30, 0x82, 0x01, 0x02]).unwrap();

        let bundle = build_bundle(Some(&system), &added, &tmp.0.join("missing"), true);

        assert_eq!((bundle.system, bundle.user, bundle.disabled), (2, 1, 0));
        assert!(bundle.pem.contains("QUFBQQ=="));
        assert!(bundle.pem.contains("QkJCQg=="));
        // DER is wrapped as PEM
        assert!(
            bundle
                .pem
                .contains("-----BEGIN CERTIFICATE-----\nMIIBAg==\n-----END CERTIFICATE-----\n")
        );
        assert!(!bundle.pem.contains("not a cert"));
        assert_eq!(bundle.pem.matches("-----BEGIN CERTIFICATE-----").count(), 3);
    }

    #[test]
    fn skips_disabled_system_certs() {
        let tmp = TempDir::new("disabled");
        let system = tmp.dir("system");
        let removed = tmp.dir("removed");
        fs::write(system.join("aaaaaaaa.0"), PEM_A).unwrap();
        fs::write(system.join("bbbbbbbb.0"), PEM_B).unwrap();
        fs::write(removed.join("aaaaaaaa.0"), PEM_A).unwrap();

        let bundle = build_bundle(Some(&system), &tmp.0.join("missing"), &removed, false);

        assert_eq!((bundle.system, bundle.user, bundle.disabled), (1, 0, 1));
        assert!(!bundle.pem.contains("QUFBQQ=="));
        assert!(bundle.pem.contains("QkJCQg=="));
    }

    #[test]
    fn excludes_user_certs_when_disabled() {
        let tmp = TempDir::new("system-only");
        let system = tmp.dir("system");
        let added = tmp.dir("added");
        fs::write(system.join("aaaaaaaa.0"), PEM_A).unwrap();
        fs::write(added.join("cccccccc.0"), PEM_B).unwrap();

        let bundle = build_bundle(Some(&system), &added, &tmp.0.join("missing"), false);

        assert_eq!((bundle.system, bundle.user), (1, 0));
        assert!(bundle.pem.contains("QUFBQQ=="));
        assert!(!bundle.pem.contains("QkJCQg=="));
    }

    #[test]
    fn tolerates_missing_and_bad_entries() {
        let tmp = TempDir::new("bad");
        let system = tmp.dir("system");
        fs::write(system.join("aaaaaaaa.0"), PEM_A).unwrap();
        fs::write(system.join("bbbbbbbb.0"), "").unwrap();
        // a directory with a cert-like name must not abort the scan
        tmp.dir("system/cccccccc.0");

        let bundle = build_bundle(Some(&system), &tmp.0.join("x"), &tmp.0.join("y"), true);
        assert_eq!((bundle.system, bundle.user), (1, 0));

        let empty = build_bundle(None, &tmp.0.join("x"), &tmp.0.join("y"), true);
        assert_eq!((empty.system, empty.user), (0, 0));
        assert!(empty.pem.is_empty());
    }
}
