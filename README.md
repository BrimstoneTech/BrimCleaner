# BrimCleanup | System Optimizer

BrimCleanup is a high-performance Windows system optimization tool built for speed and security. It helps you manage installed software, reclaim disk space by removing system junk, and monitor your PC's health in real-time.

---

## 🚀 Getting Started

When you launch BrimCleanup, the application automatically initializes its **Secure Vault** and performs an initial health check of your primary storage drive.

- **Dashboard**: Your command center for system oversight.
- **Sidebar**: Navigate between Software management, Storage analysis, and the Vault.

---

## 🛠️ Installation & Testing

To install and test BrimCleanup locally, follow these steps:

### Prerequisites
- [Node.js](https://nodejs.org/) (v18+)
- [Rust](https://www.rust-lang.org/) (latest stable)
- [WebView2 Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (usually pre-installed on Windows 10/11)

### Steps
1.  **Clone the Repository**:
    ```bash
    git clone <your-repository-url>
    cd BrimCleanup
    ```
2.  **Install Dependencies**:
    ```bash
    npm install
    ```
3.  **Run in Development Mode**:
    ```bash
    npm run tauri dev
    ```
    This will launch the application window with hot-reloading enabled.
4.  **Build the Installer**:
    ```bash
    npm run tauri build
    ```
    The compiled `.exe` or `.msi` will be located in `src-tauri/target/release/bundle/`.

---

## 🏠 Dashboard & Monitoring

The Dashboard provides a live view of your system's performance and health.

### Real-Time Stats
- **CPU Usage**: Monitor processor load to identify performance bottlenecks.
- **RAM Utilization**: Track memory consumption in real-time.
- **Storage Health**: View your primary drive's health status (Good, Warning, or Critical) and available space.

---

## 📦 Software Management

BrimCleanup provides a deep-scan utility to manage your installed applications.

1.  **Scan System**: Click "Scan System" in the Software Inventory card. The app will audit the Windows Registry and WMI components to find all installed programs.
2.  **View Inventory**: A table will appear listing program names and versions.
3.  **Uninstall**: Click the "Uninstall" button next to any application to launch its official uninstaller. 

---

## 🧹 Maintenance & Junk Cleanup

Reclaim gigabytes of wasted space by removing temporary files that Windows often leaves behind.

1.  **Analyze Junk**: Click "Analyze Junk" to scan for temporary files, system caches, and prefetch data.
2.  **Review Results**: The app will display the total amount of "cleanable" data found.
3.  **Quick Clean**: Click "Quick Clean" to safely delete these files.

---

## 🔒 Secure Vault

Your privacy is paramount. BrimCleanup includes an integrated **Secure Vault** that uses AES-256-GCM encryption.

- **Automated Persistence**: Your scan results and system inventory are automatically encrypted and saved.
- **Seamless Loading**: When you restart the app, it restores your previous scan data from the encrypted vault.
- **Security Standards**: Argon2 for key derivation and AES-GCM for data encryption.

---

## ⚙️ Environment Configuration

BrimCleanup requires specific editions of Rust dependencies to maintain compatibility with `rust-analyzer` in certain environments:
- **Rust Edition**: 2021
- **Key Dependencies**: `sysinfo 0.29`, `rand 0.8`, `walkdir 2.4`

---

## 📄 License
[Insert License Here]
