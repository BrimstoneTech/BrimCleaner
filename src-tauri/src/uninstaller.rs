use std::process::Command;

#[derive(Debug, thiserror::Error)]
pub enum UninstallError {
    #[error("Failed to start uninstaller: {0}")]
    LaunchError(String),
    #[error("Uninstaller exited with error code: {0}")]
    ExitError(i32),
    #[error("No uninstall string provided")]
    MissingString,
}

pub struct Uninstaller;

impl Uninstaller {
    /// Executes an uninstall string.
    /// Handles MSI product codes (msiexec /x {GUID}) and standard EXE paths.
    pub fn run(uninstall_string: &str) -> Result<(), UninstallError> {
        let trimmed = uninstall_string.trim();
        if trimmed.is_empty() {
            return Err(UninstallError::MissingString);
        }

        log::info!("Executing uninstall: {}", trimmed);

        // CREATE_NO_WINDOW = 0x08000000 (though usually uninstallers are GUI)
        // We'll run it normally but wait for exit.

        let parts: Vec<&str> = if trimmed.starts_with('"') {
            // Handle quoted paths like "C:\Path\To\Uninstall.exe" /S
            let mut split = trimmed[1..].splitn(2, '"');
            let path = split.next().unwrap_or("");
            let args = split.next().unwrap_or("").trim();
            vec![path, args]
        } else {
            // Handle space-separated like msiexec /x {GUID}
            trimmed.splitn(2, ' ').collect()
        };

        let program = parts[0];
        let args = parts.get(1).unwrap_or(&"");

        let mut cmd = Command::new(program);
        if !args.is_empty() {
            // This is a naive split; ideally we use Win32 CommandLineToArgvW
            for arg in args.split_whitespace() {
                cmd.arg(arg);
            }
        }

        let status = cmd
            .status()
            .map_err(|e| UninstallError::LaunchError(e.to_string()))?;

        if status.success() {
            Ok(())
        } else {
            Err(UninstallError::ExitError(status.code().unwrap_or(-1)))
        }
    }
}
