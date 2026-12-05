# GitHub Release Tracker (edisi Rust)

Aplikasi Windows kecil dan portabel untuk memantau rilis terbaru dari proyek yang kamu ikuti (GitHub, GitLab, Codeberg, Gitea / Forgejo, dan server self-hosted), dan memberi tahu saat ada rilis baru. Tanpa akun, tanpa login, tanpa token.

> **Catatan rewrite:** proyek ini adalah tulis ulang total, dengan Rust dan antarmuka Win32 native, dari aplikasi Python / tkinter saya sebelumnya: **[github-release-tracker](https://github.com/santosasarno-code/github-release-tracker)**. Fiturnya sama dan memakai `projects.json` yang sama, jadi kamu bisa berpindah antar keduanya tanpa kehilangan daftar. Versi Python tetap tersedia.

Berupa satu `.exe` kecil tanpa instalasi.

🇬🇧 [Read in English](README.md)

## Fitur

- Tambah proyek dengan menempel URL GitHub atau `owner/repo`
- **Host lain, caranya sama.** Tempel URL proyek di **GitLab** (`gitlab.com` atau server sendiri, termasuk grup dan subgrup), **Codeberg**, **Gitea**, **Forgejo**, atau server self-hosted dari semuanya. Hanya repo publik, tanpa token. Hanya **rilis resmi** yang dipantau: proyek yang hanya punya tag (atau belum punya apa-apa) ditolak saat ditambahkan
- Lihat nama proyek, repositori, rilis saat ini, tanggal terbit, dan status sekaligus
- **Check for updates** menyegarkan semua proyek; rilis yang lebih baru ditandai `Update available: v1.0 -> v1.1`
- **Mark as seen** menghapus tanda setelah kamu selesai dengan pembaruan itu
- Klik dua kali baris proyek (atau **Open release page**) untuk membuka halaman rilisnya; klik dua kali pada nama di kolom **Project** akan me-rename
- **Ganti nama** proyek: klik ikon pensil yang muncul saat kursor di atas proyek, atau pilih lalu tekan **F2**, atau klik kanan > Rename, atau klik dua kali pada nama. *Reset name* mengembalikan nama dari GitHub
- Klik header **Project**, **Repository**, **Source**, **Published**, atau **Status** untuk mengurutkan (klik lagi untuk membalik)
- Kolom **Source** menunjukkan asal tiap proyek (GitHub, GitLab, Codeberg, atau alamat server Anda sendiri); klik headernya untuk mengurutkan. Kotak pencarian juga mencocokkannya.
- **Filter** daftar: ketik di kotak pencarian (Ctrl+F untuk pindah ke sana, Esc untuk mengosongkan) agar hanya proyek yang namanya atau repositorinya memuat semua kata yang diketik yang tampil, dan/atau pilih *Show:* All projects / ★ Favorites / Updates available / Errors / Up to date / No releases. Ini hanya mengubah tampilan; tidak ada yang dihapus atau disimpan berbeda. Kotak menampilkan "n of m".
- **Favorit**: klik kanan > *Add to favorites* (bisa untuk beberapa baris terpilih; menjadi *Remove from favorites* jika semua yang dipilih sudah favorit). Favorit diberi ★ sebelum nama; bintang hanya tampilan, jadi ganti nama, pengurutan, dan pencarian memakai nama biasa. Tampilkan hanya favorit lewat *Show:* ★ Favorites.
- **Check selected** (klik kanan): cek ulang hanya proyek yang dipilih. *Check for updates* tetap mengecek semuanya.
- **Copy version** (klik kanan, atau **Ctrl+C**): menyalin teks *Current release* dari proyek yang dipilih, satu baris per proyek (misalnya `v1.2.3`, `v1.2.3 (pre-release)` atau `v1.2.3 (tag)`). Proyek tanpa rilis dilewati.
- Proyek yang **mendorong tag sebelum Release dipublikasikan** menampilkan `(tag)` dan `(release not published yet)` sampai Release-nya ada, lalu diperbarui sendiri pada pengecekan berikutnya.
- Proyek yang repositorinya **dihapus atau dijadikan private** menampilkan error merah *Not found (deleted or private)*, rilis terakhir tetap tersimpan, dan pulih sendiri jika repositorinya kembali. Server yang sedang down menampilkan *Server down (HTTP 5xx). Try later.*
- Saat **batas API GitHub** tercapai, pengecekan berhenti, tidak ada proyek yang ditandai error, dan bar status menyebut berapa proyek yang belum dicek serta kapan batas direset. Isi token di Settings untuk batas lebih tinggi.
- Jendela **mengingat ukuran, posisi (termasuk monitor) dan status maximize**. Jika monitor itu sudah tidak ada, jendela dibuka di monitor utama. Untuk mereset, tutup aplikasi lalu hapus entri `"window"` di bawah `"settings"` pada `projects.json`.
- **Import / Export** daftar sebagai `.json` (gabung atau ganti saat import; token tidak pernah diekspor)
- Mode **terang / gelap**: klik ikon bulan / matahari di kanan bawah (awalnya mengikuti tema Windows)
- Lebar kolom ikut proporsional saat jendela diubah ukurannya; seret batas kolom untuk mengubah proporsi
- Mendukung DPI tinggi per monitor; garis tipis pemisah antar baris dan kolom
- Portabel: satu `.exe`, tanpa installer, tanpa registry. Data berupa `projects.json` di sebelah exe (cadangan di `%APPDATA%\GitHubReleaseTracker` bila foldernya hanya-baca)

Aplikasi hanya membaca informasi rilis. Tidak mengunduh atau memasang apa pun.

## Keyboard dan mouse

### Menambah dan memfilter
| Aksi | Cara |
|---|---|
| Menambah proyek di kotak atas | **Enter**, atau tombol *Add project* |
| Pindah ke kotak Filter | **Ctrl+F** |
| Mengosongkan filter (teks dan status) | **Esc** di kotak Filter, atau tombol *Clear* |

### Memilih proyek
| Aksi | Cara |
|---|---|
| Pilih satu | Klik baris |
| Tambah atau lepas satu baris dari pilihan | **Ctrl+klik** |
| Pilih satu rentang | **Shift+klik**, atau **Shift+Atas / Bawah** |
| Lompat ke proyek pertama / terakhir | **Home** / **End** |
| Menggeser pilihan | **Atas / Bawah** |
| Pilih semua proyek yang tampil | **Ctrl+A** |

Hanya baris yang terlihat yang terpilih, jadi saat filter aktif, *Remove* dan *Mark as seen* hanya berlaku pada baris itu.

### Mengelola proyek
| Aksi | Cara |
|---|---|
| Ganti nama proyek terpilih | **F2**, atau klik dua kali pada nama di kolom **Project**, atau ikon pensil saat kursor di atas baris, atau klik kanan > Rename |
| Simpan / batalkan ganti nama | **Enter** / **Esc** |
| Membuka halaman rilis | Klik dua kali di kolom mana pun kecuali **Project**, atau *Open release page* |
| Menghapus proyek terpilih | **Delete**, atau *Remove* (selalu bertanya dulu) |
| Salin teks rilis saat ini | **Ctrl+C**, atau klik kanan > *Copy version* |
| Menu baris | **Klik kanan** baris: Open release page, Open repository, Check selected, Copy version, Mark as seen, Add to favorites, Rename, Reset name, Include pre-releases, Remove. Klik kanan pada baris yang belum terpilih akan memilihnya dulu |

### Daftar dan jendela
| Aksi | Cara |
|---|---|
| Mengurutkan | Klik header **Project**, **Repository**, **Source**, **Published**, atau **Status**; klik lagi untuk membalik |
| Mengubah lebar kolom | Seret garis pembatas di header |
| Menggulir | Roda mouse |
| Menyalin teks status | **Klik kanan** bar status > Copy |
| Kotak teks | Klik kanan untuk Cut / Copy / Paste / Select all |
| Beralih gelap / terang | Tombol bulan / matahari di kanan bawah |

## Yang kamu butuhkan

| Saya ingin... | Yang dibutuhkan |
|---|---|
| **Memakai aplikasinya** | Windows 10 atau 11 dan koneksi internet. Tidak ada yang lain. |
| **Membuat `.exe` sendiri** (`build.bat`) | [Rust](https://rustup.rs) (pilihan bawaan "MSVC") dan **Build Tools for Visual Studio** dengan workload *Desktop development with C++* (sudah termasuk Windows SDK). Internet untuk build pertama (mengunduh beberapa crate). |

## Backup Google Drive

Settings > **Drive backup...** menyimpan salinan berdatum dari daftar proyek di Google Drive Anda sendiri, jadi PC yang hilang tidak menghilangkan daftar. Manual: **Back up now**, dan **Restore...** (pilih salah satu dari 10 terakhir, lalu Merge atau Replace seperti Import). Aplikasi hanya melihat file yang dibuatnya sendiri (scope `drive.file`). Token GitHub tidak pernah ada di backup. Sign-in Google disimpan terenkripsi untuk user Windows Anda di `google-drive.dat` (tidak berguna di PC atau user Windows lain: klik Connect lagi di sana).

Aplikasi tidak punya akun Google bersama, jadi Anda membuat "OAuth client" Google Cloud gratis satu kali. Console Google kadang berubah; nama-nama di bawah adalah yang tampil saat tulisan ini dibuat.

### Setup satu kali

1. Buka **https://console.cloud.google.com** dan login dengan akun Google yang Drive-nya mau dipakai. Kalau belum punya project, Google membuat satu bernama *My First Project*; boleh dipakai (atau buat baru lewat pemilih project di bagian atas).
2. **Aktifkan Drive API.** Menu **APIs & Services > Library**, cari `Google Drive API`, buka hasil yang bernama persis itu dan klik **Enable**. Halamannya lalu menampilkan Status **Enabled** (banner "you may need to create credentials" boleh diabaikan).
3. **Atur layar persetujuan.** Buka **Google Auth Platform** (lewat menu atau pencarian). Klik **Get started** dan isi: App name (misal `GitHub Release Tracker`), User support email, Audience **External**, Contact email, setujui kebijakan, **Create**. Google mengonfirmasi dengan "OAuth configuration created!".
4. **Tambahkan diri sendiri sebagai test user.** Google Auth Platform > **Audience**: status publikasi *Testing*. Di *Test users* klik **Add users**, masukkan akun Google yang akan dipakai login, **Save**. Tanpa ini Google menolak login ("Access blocked").
5. **Buat client.** Google Auth Platform > **Clients** > **Create client**. Application type **Desktop app**, nama bebas (misal `release-tracker-desktop`), **Create**.
6. **Unduh JSON sekarang.** Di dialog yang muncul klik **Download JSON**. Google menampilkan client secret hanya sekali: setelah itu halaman client hanya menampilkan ujungnya (`****ABCD`) dan menyatakan melihat atau mengunduh secret tidak tersedia lagi. Kalau terlewat, buka client lalu klik **Add secret**, dan unduh atau salin secret baru saat muncul. Biarkan secret lama tetap aktif sampai yang baru terbukti berfungsi.
7. **Pasang filenya.** Ganti nama file hasil unduhan menjadi persis `google-oauth.json` dan taruh di sebelah `projects.json` (atau di sebelah exe). Kalau Anda hanya punya id dan secret sebagai teks, buat filenya sendiri:
   ```json
   { "client_id": "1234-abcd.apps.googleusercontent.com", "client_secret": "GOCSPX-..." }
   ```
8. Jalankan aplikasi: Settings > **Drive backup...**. Statusnya "Not connected". Klik **Connect**; browser terbuka. Pilih akun Anda. Karena ini project Google Anda sendiri yang belum diverifikasi, kemungkinan muncul "Google hasn't verified this app": itu wajar, pilih **Continue** (atau **Advanced**, lalu lanjutkan). Izinkan akses. Browser menyatakan tab boleh ditutup dan jendela aplikasi menampilkan **Connected**.
9. Klik **Back up now**, lalu lihat di Drive Anda folder **GitHub Release Tracker**.

Windows Firewall mungkin bertanya sekali tentang aplikasi ini: login memakai port lokal sementara (`127.0.0.1`) hanya untuk menerima jawaban Google. Mengizinkan jaringan privat sudah cukup.

### Jaga `google-oauth.json`, dan pakai ulang di PC baru

- File ini berisi client id dan secret Anda. Tidak terikat ke satu PC, jadi **file yang sama bisa dipakai di semua komputer Anda**: tidak perlu membuat client baru.
- **Simpan satu salinan di tempat aman** yang Anda kuasai (password manager, folder terenkripsi, atau flashdisk). Jangan taruh di GitHub, folder publik atau yang dibagikan, atau chat. File ini ada di `.gitignore`, tetapi itu hanya melindungi dari commit yang tidak sengaja.
- **PC baru:** salin `google-oauth.json` ke sebelah `projects.json` (atau exe), buka Drive backup... > **Connect**, login lagi, lalu **Restore...** dan pilih Replace. `google-drive.dat` tidak bisa disalin; Connect lagi akan membuat yang baru.
- **Hilang atau bocor?** Buka client di console > **Add secret**, masukkan secret baru ke `google-oauth.json`, pastikan Connect berhasil, lalu nonaktifkan atau hapus secret lama.
- Tanpa file ini, jendela Drive backup hanya menjelaskan apa yang kurang; bagian lain aplikasi tidak berubah.

### Perlu diketahui

- Selama project Google berstatus *Testing*, Google bisa membuat sign-in kedaluwarsa setelah sekitar 7 hari; klik **Connect** lagi. Backup di Drive Anda tetap ada.
- OAuth client yang tidak dipakai bisa dihapus Google setelah sekitar 6 bulan tanpa aktivitas (console menampilkan pemberitahuannya); sesekali melakukan backup dihitung sebagai pemakaian.
- Untuk mencabut akses aplikasi sepenuhnya: akun Google > Security > akses pihak ketiga > hapus. **Disconnect** di aplikasi melakukannya untuk Anda: aplikasi meminta Google mencabut akses, lalu menghapus sign-in lokal (`google-drive.dat`). Jika Google tidak bisa dihubungi, tidak ada yang berubah dan aplikasi memberi tahu.

### Masalah

| Yang terlihat | Kemungkinan penyebab |
|---|---|
| "google-oauth.json was not found" | Nama salah (misal `client_secret_...json`) atau tidak di sebelah `projects.json` / exe |
| "is not usable: client_id ..." | Bukan client tipe Desktop app, atau isi file tidak lengkap |
| Google: "Access blocked" | Akun Anda belum ada di *Test users* (langkah 4) |
| "Google rejected the client id or secret" | Secret lama atau salah: pakai **Add secret** dan perbarui file |
| "Google Drive API is not enabled in your Google Cloud project" | Langkah 2 dilakukan di project lain, atau belum |
| "Sign-in timed out" | Login di browser tidak selesai dalam 5 menit: coba lagi |
| "Google sign-in expired" | Klik **Connect** lagi (lihat status Testing di atas) |
| "Could not connect to Google" | Tidak ada internet, atau firewall / proxy memblokir aplikasi |

## Cara build

1. Pasang dua hal di atas, lalu buka jendela **baru**.
2. Klik dua kali `build.bat`.
3. Hasilnya ada di `dist\`:
   - `GitHubReleaseTracker.exe`
   - `GitHubReleaseTracker.exe.sha256`
   - `release-notes-vX.Y.Z.md` (tempel ke release GitHub)

Langkah rilis lengkap ada di [RELEASING.md](RELEASING.md), termasuk opsi GitHub Actions.

Manual: `cargo test --lib` menjalankan tes logika, `cargo build --release` menghasilkan `target\release\github-release-tracker.exe`.

## Pemecahan masalah

| Masalah | Yang dilakukan |
|---|---|
| "Network error: cannot verify the server's security certificate" (juga muncul untuk masalah sertifikat di pengecekan mana pun) | Windows tidak memercayai sertifikat yang ditunjukkan GitHub. Penyebab umum: "HTTPS scanning" antivirus atau VPN / proxy yang menandatangani ulang lalu lintas, tanggal atau jam PC salah, atau Windows belum punya sertifikat root yang biasanya diunduh otomatis. Coba: atur tanggal dan jam yang benar, jalankan Windows Update, buka https://github.com sekali di Microsoft Edge, lalu cek lagi. Aplikasi tidak pernah mematikan pemeriksaan sertifikat, jadi tidak ada opsi "abaikan". |
| Proyek menampilkan `(release not published yet)` | Entri terbarunya baru berupa tag; Release-nya belum dipublikasikan. Diperbarui sendiri pada pengecekan berikutnya. |

## Pengaturan dan data

- `projects.json` kompatibel dengan versi Python di kedua arah (nama kustom diabaikan oleh versi Python lebih lama dari 1.1.0).
- Token GitHub opsional (Settings) disimpan terenkripsi untuk user Windows Anda di `github-token.dat` di sebelah `projects.json` (bukan di dalam `projects.json`), dan tidak pernah diekspor atau dimasukkan ke backup. Token dari `projects.json` versi lama dipindahkan otomatis ke sana. File itu tidak berguna jika disalin ke PC atau user Windows lain: isi token lagi. Edisi Python (1.7.0 ke atas) membaca dan menulis file yang sama. Pemakaian biasa tidak membutuhkannya: rilis dibaca dari feed publik GitHub. Token hanya dikirim ke `github.com`, tidak pernah ke host lain.
- Proyek di host lain dibaca lewat API publik host itu (GitLab: `/api/v4/projects/<path>/releases`, Gitea / Forgejo / Codeberg: `/api/v1/repos/<owner>/<repo>/releases`). Rilis draf dan rilis "upcoming" GitLab diabaikan. Untuk server yang tidak dikenal, aplikasi mencoba API Gitea / Forgejo dulu lalu GitLab, satu kali, saat proyek ditambahkan. Token tidak pernah dikirim ke host ini (token GitHub opsional hanya dipakai untuk `github.com`).
- Tautan yang tersimpan di data kamu hanya dibuka jika mengarah ke host proyek itu sendiri.
- Host lain: hanya repo publik (tanpa token), hanya rilis resmi (bukan tag saja), dan GitLab tidak punya penanda pre-release. Server self-hosted dengan sertifikat yang tidak dipercaya Windows ditolak (aplikasi tidak pernah mematikan pemeriksaan sertifikat). Alamat `http://` hanya dipakai kalau kamu mengetiknya.
- Versi lama (sebelum ini) tidak memahami proyek dari host lain: proyek itu dilewati saat membaca `projects.json` dan hilang saat menyimpan. Pakai versi baru di semua tempat yang berbagi file itu.

## Lisensi

MIT. Lihat [LICENSE](LICENSE).
