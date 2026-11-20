//! Sends the cutter commands to the cutter. The port of a cutter is one of:
//!
//! - a COM or LPT port (`COM3`): opened as a device;
//! - the name of a Windows printer (`Cutter`): the commands go to its print
//!   queue as a RAW job, so a USB cutter that Windows sees as a printer
//!   (for example the Vevor SK-1350A, "USB Printing Support") needs no
//!   share, no network sign-in and no COM port;
//! - a shared printer (`\\localhost\Cutter`) or a file (`cut.plt`): made
//!   like a file.
//!
//! GinkgoCut and GinkgoCutFL both use this module.

use std::io::Write;

/// Where the commands of a port go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A COM or LPT port (`\\.\COM3`) or `/dev/…`: opened, never made.
    Device(String),
    /// A Windows printer, by its name: a RAW print job.
    Printer(String),
    /// A shared printer or a file: made (a new print job, or a new file).
    File(String),
    /// A bare name (no folder, no extension) that is no printer of this
    /// computer: an error, not a file of that name in some folder.
    NoPrinter(String),
}

/// The path that the operating system opens for a port name: `COM3`
/// becomes `\\.\COM3` on Windows (a COM port above 9 needs it).
pub fn port_path(port: &str) -> String {
    let p = port.trim();
    let upper = p.to_ascii_uppercase();
    let is_dev = (upper.starts_with("COM") || upper.starts_with("LPT"))
        && upper.len() > 3
        && upper[3..].chars().all(|c| c.is_ascii_digit());
    if cfg!(windows) && is_dev {
        format!(r"\\.\{p}")
    } else {
        p.to_string()
    }
}

/// True for a device that is there already: a COM or LPT port (`\\.\COM3`)
/// or `/dev/…`. It is opened, never made. A shared printer
/// (`\\localhost\Cutter`) is not: Windows makes a new print job for each
/// send, and "open an existing one" fails with "The system cannot find the
/// file specified".
pub fn is_device(path: &str) -> bool {
    path.starts_with(r"\\.\") || path.starts_with("/dev/")
}

/// Where the commands for `port` go. `printers` are the names of the
/// printers of this computer ([`printer_names`]). A device wins over a
/// printer of the same name; a printer wins over a file.
pub fn target(port: &str, printers: &[String]) -> Target {
    let p = port.trim();
    let path = port_path(p);
    if is_device(&path) {
        return Target::Device(path);
    }
    if let Some(name) = printers.iter().find(|n| n.eq_ignore_ascii_case(p)) {
        return Target::Printer(name.clone());
    }
    let bare = !p.contains(['\\', '/', ':']) && std::path::Path::new(p).extension().is_none();
    if bare {
        return Target::NoPrinter(p.to_string());
    }
    Target::File(path)
}

/// The names of the printers of this computer (Windows only; empty
/// elsewhere).
pub fn printer_names() -> Vec<String> {
    #[cfg(windows)]
    {
        let mut names: Vec<String> = printers::get_printers().into_iter().map(|p| p.system_name).collect();
        names.sort_by_key(|n| n.to_lowercase());
        names
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Sends the bytes to the port of the cutter. `job` names the print job
/// (it shows in the print queue).
pub fn send_bytes(port: &str, job: &str, data: &[u8]) -> std::io::Result<()> {
    if port.trim().is_empty() {
        return Err(std::io::Error::other(
            "no port is set. Type the port of the cutter (for example COM3) or choose its printer (for example Cutter).",
        ));
    }
    // Only a port that could be a printer name needs the list.
    let path = port_path(port);
    let printers = if is_device(&path) { Vec::new() } else { printer_names() };
    match target(port, &printers) {
        Target::Device(path) => {
            let mut f = std::fs::OpenOptions::new().write(true).open(&path)?;
            f.write_all(data)?;
            f.flush()
        }
        Target::File(path) => {
            let mut f = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(&path)?;
            f.write_all(data)?;
            f.flush()
        }
        Target::Printer(name) => print_raw(&name, job, data),
        Target::NoPrinter(name) => Err(std::io::Error::other(format!(
            "this computer has no printer \"{name}\". Choose the printer of the cutter in Settings (Printer), or type a port (COM3) or a file (cut.plt)."
        ))),
    }
}

/// A RAW print job: the printer driver does not change the bytes.
#[cfg(windows)]
fn print_raw(name: &str, job: &str, data: &[u8]) -> std::io::Result<()> {
    use printers::common::base::job::PrinterJobOptions;
    use printers::common::converters::Converter;
    let printer = printers::get_printer_by_name(name)
        .ok_or_else(|| std::io::Error::other(format!("the printer \"{name}\" is not there")))?;
    let options = PrinterJobOptions {
        name: Some(job),
        raw_properties: &[("document-format", "RAW")],
        converter: Converter::None,
    };
    printer
        .print(data, options)
        .map(|_| ())
        .map_err(|e| std::io::Error::other(format!("the printer \"{name}\": {}", e.message)))
}

#[cfg(not(windows))]
fn print_raw(name: &str, _job: &str, _data: &[u8]) -> std::io::Result<()> {
    Err(std::io::Error::other(format!(
        "\"{name}\": printers are Windows only; type a port or a file"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn port_names() {
        if cfg!(windows) {
            assert_eq!(port_path("COM12"), r"\\.\COM12");
            assert_eq!(port_path("lpt1"), r"\\.\lpt1");
            assert!(is_device(&port_path("COM3")));
        }
        assert_eq!(port_path(r"\\localhost\Cutter"), r"\\localhost\Cutter");
        assert_eq!(port_path("COMMON.plt"), "COMMON.plt");
        assert!(send_bytes("", "test", b"IN;").is_err());
    }

    /// The shop: the Vevor is the printer "Cutter" (USB Printing Support).
    #[test]
    fn a_printer_name_goes_to_the_print_queue() {
        let p = names(&["Brother MFC", "Cutter", "Microsoft Print to PDF"]);
        assert_eq!(target("Cutter", &p), Target::Printer("Cutter".into()));
        assert_eq!(target(" cutter ", &p), Target::Printer("Cutter".into()));
        assert_eq!(
            target("Microsoft Print to PDF", &p),
            Target::Printer("Microsoft Print to PDF".into())
        );
        // A bare name that is no printer here: an error, never a file
        // "Plotter" in some folder that looks like a sent cut.
        assert_eq!(target("Plotter", &p), Target::NoPrinter("Plotter".into()));
        assert_eq!(target("Cutter", &[]), Target::NoPrinter("Cutter".into()));
        let e = send_bytes("No Such Cutter Printer", "test", b"IN;").unwrap_err();
        assert!(e.to_string().contains("no printer \"No Such Cutter Printer\""));
        // With a folder or an extension it is a file.
        assert_eq!(target("cut.plt", &p), Target::File("cut.plt".into()));
        assert_eq!(target(r"C:\out\cut", &p), Target::File(r"C:\out\cut".into()));
        assert_eq!(target("out/cut", &p), Target::File("out/cut".into()));
    }

    /// A shared printer is made like a file (a new print job), not opened
    /// like a COM port: that failed with "cannot find the file specified".
    #[test]
    fn a_shared_printer_is_not_a_device() {
        let p = names(&["Cutter"]);
        assert!(is_device(r"\\.\COM3"));
        assert!(is_device("/dev/ttyUSB0"));
        assert!(!is_device(r"\\localhost\Cutter"));
        assert_eq!(
            target(r"\\localhost\Cutter", &p),
            Target::File(r"\\localhost\Cutter".into())
        );
        if cfg!(windows) {
            assert_eq!(target("COM3", &p), Target::Device(r"\\.\COM3".into()));
            // A printer named like a COM port is still the port.
            assert_eq!(target("COM3", &names(&["COM3"])), Target::Device(r"\\.\COM3".into()));
            // `\\?\C:\…` starts with `\\` like a shared printer: it is made.
            let dir = std::env::temp_dir().join(format!("cut-port-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let new = format!(r"\\?\{}", dir.join("new.plt").display());
            send_bytes(&new, "test", b"IN;").unwrap();
            assert_eq!(std::fs::read(dir.join("new.plt")).unwrap(), b"IN;");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn send_to_a_file() {
        let dir = std::env::temp_dir().join(format!("cut-port-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("out.plt");
        send_bytes(f.to_str().unwrap(), "test", b"IN;PU0,0;").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"IN;PU0,0;");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
