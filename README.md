![Asta — browser ringan untuk Linux dan Windows](assets/banner.png)

<p align="center">
  <a href="https://github.com/Fadhips/Asta/raw/refs/heads/main/downloads/asta-browser_0.4.0_amd64.deb"><img src="assets/download-linux.svg" alt="Download Asta untuk Linux Mint 64-bit  ·  .deb  ·  482 KiB" width="284"></a>
  &nbsp;
  <a href="https://github.com/Fadhips/Asta/releases/download/v0.4.1-windows/Asta-0.4.1-Setup-x64.exe?download=1"><img src="assets/download-windows.svg" alt="Download Asta untuk Windows 64-bit  ·  .exe  ·  955 KiB" width="284"></a>
</p>

# Asta

Asta adalah peramban Rust dengan tab, bilah alamat, pencarian DuckDuckGo HTML, dan navigasi kembali, maju, serta muat ulang. Versi awal ini memprioritaskan Linux Mint 22.x 64-bit.

<p align="center">
  <img src="assets/preview-day.jpg" width="48%" alt="Beranda Asta dalam mode terang">
  <img src="assets/preview-night.jpg" width="48%" alt="Beranda Asta dalam mode malam">
</p>

Gunakan kolom tengah untuk mencari atau membuka alamat. Pintasan YouTube, GitHub, dan Wikipedia membuka situs secara langsung. Klik ikon bulan atau matahari di kanan bilah alamat untuk mengganti tema. Asta menyimpan pilihan ini untuk sesi berikutnya. Situs web bisa memiliki pengaturan tema sendiri.

## Penghemat memori

Di Linux Mint, saat tiga halaman web atau lebih terbuka, Asta mempertahankan halaman yang terakhir dipilih dan melepaskan halaman latar yang bisa dimuat ulang. Judul tab tidur tampil miring dan lebih redup. Pilih tab untuk memuat ulang halamannya dengan riwayat mundur dan maju yang tersimpan di RAM. Pemulihan tab tidak menambah hitungan kunjungan.

Tab yang sedang memuat, memakai mikrofon, kamera atau berbagi layar tetap aktif. Tab yang mendeteksi perubahan formulir, pengiriman data, pemutaran media, atau pembukaan jendela terkait juga dipertahankan. Web aplikasi yang menyimpan perubahan hanya dalam JavaScript bisa kehilangan keadaan sementara saat dimuat ulang. Tab tidur memerlukan koneksi untuk mengambil ulang konten daring.

Di Windows, Asta meminta WebView2 menurunkan penggunaan memori untuk tab tersembunyi jika runtime mendukungnya.

## Cookie dan tab Incognito

Tab biasa berbagi cookie sesuai masa berlaku yang ditentukan situs. Di Linux, Asta menyimpan cookie persisten di `~/.local/share/layar/cookies/cookies.sqlite`. Di Windows, WebView2 mengelolanya dalam profil Asta.

Klik **Incognito** untuk membuka tab privat. Tab privat Linux berbagi satu sesi sementara sampai tab privat terakhir ditutup. Di Windows, Asta memeriksa mode InPrivate sebelum membuka alamat. Tautan yang membuka tab baru dari halaman privat mengikuti mode asalnya. Tombol **+** membuka tab biasa.

Beranda biasa menampilkan hingga tiga halaman yang sudah dibuka setidaknya dua kali sejak pembaruan. Asta hanya menyimpan hingga 48 alamat HTTP atau HTTPS beserta jumlah kunjungannya. Parameter kueri, fragmen URL, halaman hasil DuckDuckGo HTML, dan kunjungan privat dikecualikan. Untuk mengosongkan daftar, tutup Asta lalu hapus `~/.local/share/asta/frequent.tsv` di Linux atau `%LOCALAPPDATA%\Asta\frequent.tsv` di Windows.

## Linux Mint

Buka paket `asta-browser_0.4.0_amd64.deb` dengan pemasang paket Mint, lalu pilih **Install Package**. Buka **Asta** melalui menu Internet atau jalankan `asta` dari terminal.

GTK 4 menampilkan beranda dan tab baru. WebKitGTK 6.0 dimuat saat situs pertama dibuka. Asta memakai direktori profil lama `~/.local/share/layar` dan cache `~/.cache/layar` untuk menjaga data pengguna versi Layar.

| Pintasan Linux | Tindakan |
| --- | --- |
| Ctrl+Shift+N | Buka tab Incognito |
| Ctrl+Shift+D | Ganti tema |
| Ctrl+L / Alt+D | Fokus ke bilah alamat |
| Ctrl+T / Ctrl+W | Buka atau tutup tab |
| Ctrl+Tab / Ctrl+Shift+Tab | Pindah tab |
| Alt+← / Alt+→ | Kembali atau maju |
| Ctrl+R / F5 | Muat ulang |

## Windows x64

Jalankan `Asta-0.4.1-Setup-x64.exe` lalu cari **Asta** di menu Start. Pemasang bekerja untuk akun aktif dan memeriksa [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). Jika diminta, pasang Evergreen Runtime lalu jalankan kembali pemasang. Profil disimpan di `%LOCALAPPDATA%\Asta\Profile`.

Versi Windows memakai WebView2 untuk bilah navigasi dan halaman web. Pemasang lama 0.4.0 mengalami kegagalan saat dibuka pada runner Windows Server 2025. Gunakan tombol di bilah atas untuk mengelola tab.

## Membangun dari sumber di Linux Mint 22

Pasang Rust melalui rustup. Paket Linux membutuhkan GTK 4, WebKitGTK 6.0, desktop-file-utils dan dpkg. Jalankan dari direktori proyek.

```sh
sudo apt install build-essential libgtk-4-1 libwebkitgtk-6.0-4 desktop-file-utils
cargo test --locked
./packaging/linux.sh
```

Untuk membuat pemasang Windows dari Linux, gunakan MinGW dan NSIS.

```sh
sudo apt install gcc-mingw-w64-x86-64 nsis
rustup target add x86_64-pc-windows-gnu
./packaging/windows.sh
```

Kedua skrip menulis pemasang ke direktori `dist/`. Ukuran pemasang tidak mencakup runtime web sistem. Bookmark, pemulihan sesi, dan ekstensi Chrome belum tersedia.

## Pengujian otomatis

[GitHub Actions](https://github.com/Fadhips/Asta/actions/workflows/desktop.yml) memasang paket Linux di Ubuntu 24.04 dan memeriksa apakah jendela Asta terbuka. Mesin Windows Server 2025 menguji pemasang baru yang dibangun dengan Rust MSVC, Windows SDK dan NSIS melalui `./packaging/windows.ps1`.

Setiap tes Windows membuka 1, 5, lalu 10 tab artikel lokal yang sama di Asta dan Chrome dengan profil baru. Tes memeriksa permintaan ke server lokal dan judul jendela. Ringkasan menampilkan median lima sampel jumlah *private bytes* seluruh proses peramban setelah jeda lima detik. Angka ini mencakup memori privat yang mungkin berada di luar RAM. Hasilnya tidak bisa dibandingkan langsung dengan PSS Linux. Situs berat, video, dan penggunaan jangka panjang belum tercakup.

### Hasil Windows 0.4.1

[Pengujian di Windows Server 2025](https://github.com/Fadhips/Asta/actions/runs/52255688612) · [Unduh CSV](https://github.com/Fadhips/Asta/releases/download/v0.4.1-windows/memory.csv)

| Tab | Asta | Chrome | Penghematan |
| ---: | ---: | ---: | ---: |
| 1 | 115,6 MiB | 261,0 MiB | 55,7% |
| 5 | 200,9 MiB | 351,7 MiB | 42,9% |
| 10 | 319,1 MiB | 451,6 MiB | 29,3% |

Dalam satu putaran ini, penghematan mengecil saat tab bertambah. Setiap skenario membuka ulang kedua aplikasi. Asta memakai kembali profil pengujian, sedangkan Chrome mendapat direktori sementara baru per skenario.
