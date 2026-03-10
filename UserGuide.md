# Brim Cleanup | User Guide

Brim Cleanup is a high-performance Windows system optimization tool built for speed and security. It helps you manage installed software, reclaim disk space by removing system junk, and monitor your PC's health in real-time.

---

## 🚀 Getting Started

When you launch Brim Cleanup, the application automatically initializes its **Secure Vault** and performs an initial health check of your primary storage drive.

- **Dashboard**: Your command center for system oversight.
- **Sidebar**: Navigate between Software management, Storage analysis, and the Vault.

---

## 🏠 Dashboard & Monitoring

The Dashboard provides a live view of your system's performance and health.

### Real-Time Stats
- **CPU Usage**: Monitor processor load to identify performance bottlenecks.
- **RAM Utilization**: Track memory consumption in real-time.
- **Storage Health**: View your primary drive's health status (Good, Warning, or Critical) and available space.

---

## 📦 Software Management

Brim Cleanup provides a deep-scan utility to manage your installed applications.

1.  **Scan System**: Click "Scan System" in the Software Inventory card. The app will audit the Windows Registry and WMI components to find all installed programs.
2.  **View Inventory**: A table will appear listing program names and versions.
3.  **Uninstall**: Click the "Uninstall" button next to any application to launch its official uninstaller. 
    > [!NOTE]
    > Brim Cleanup uses the original uninstaller strings provided by the software vendors to ensure a clean removal.

---

## 🧹 Maintenance & Junk Cleanup

Reclaim gigabytes of wasted space by removing temporary files that Windows often leaves behind.

1.  **Analyze Junk**: Click "Analyze Junk" to scan for temporary files, system caches, and prefetch data.
2.  **Review Results**: The app will display the total amount of "cleanable" data found.
3.  **Quick Clean**: Click "Quick Clean" to safely delete these files.
    > [!TIP]
    > Regular cleanup can improve system responsiveness and free up valuable SSD/HDD space.

---

## 🔒 Secure Vault

Your privacy is paramount. Brim Cleanup includes an integrated **Secure Vault** that uses AES-256-GCM encryption.

- **Automated Persistence**: Your scan results and system inventory are automatically encrypted and saved.
- **Seamless Loading**: When you restart the app, it restores your previous scan data from the encrypted vault, so you don't have to re-scan every time.
- **Industry Standard**: We use Argon2 for key derivation and AES-GCM for data encryption, ensuring your system profile stays private.

---

## 🛠️ System Requirements
- **Operating System**: Windows 10 or 11.
- **Permissions**: Administrative privileges are recommended for deep cleaning (e.g., Prefetch and System Temp folders) and launching certain uninstallers.
