// app.js: satu-satunya JavaScript buatan sendiri, tanpa library selain htmx.
//
// Tidak ada JavaScript inline di template (tanpa onclick, <script> inline,
// atau hx-on), supaya Content-Security-Policy ketat bisa dipasang.
(function () {
  "use strict";

  // ---------- Notifikasi saat request htmx gagal ----------

  function tampilkanNotifikasi(teks) {
    var wadah = document.getElementById("notifikasi");
    if (!wadah) {
      return;
    }
    var el = document.createElement("div");
    el.className = "notifikasi";
    el.setAttribute("role", "alert");
    el.textContent = teks; // textContent, bukan innerHTML, agar aman dari XSS
    wadah.appendChild(el);
    setTimeout(function () {
      el.remove();
    }, 6000);
  }

  document.addEventListener("htmx:responseError", function (event) {
    var xhr = event.detail.xhr;
    var teks = "Terjadi kesalahan.";
    if (xhr && xhr.responseText && xhr.responseText.length < 300 &&
        xhr.responseText.indexOf("<") === -1) {
      teks = xhr.responseText;
    }
    tampilkanNotifikasi(teks + " (kode " + (xhr ? xhr.status : "?") + ")");
  });

  document.addEventListener("htmx:sendError", function () {
    tampilkanNotifikasi("Tidak bisa terhubung ke server. Periksa koneksi lalu coba lagi.");
  });

  // ---------- Klik: tombol cetak dan nominal cepat ----------

  document.addEventListener("click", function (event) {
    var cetak = event.target.closest("[data-aksi='cetak']");
    if (cetak) {
      event.preventDefault();
      window.print();
      return;
    }

    var nominal = event.target.closest("[data-nominal]");
    if (nominal) {
      event.preventDefault();
      var dibayar = document.getElementById("input-dibayar");
      if (!dibayar) {
        return;
      }
      var nilai = nominal.getAttribute("data-nominal");
      if (nilai === "pas") {
        var ringkasan = document.querySelector("#ringkasan [data-total]");
        nilai = ringkasan ? ringkasan.getAttribute("data-total") : "";
      }
      dibayar.value = nilai;
      // Picu event input agar ringkasan dihitung ulang oleh htmx.
      dibayar.dispatchEvent(new Event("input", { bubbles: true }));
    }
  });

  // ---------- Layar kasir ----------

  function kotakCari() {
    return document.getElementById("kotak-cari");
  }

  // Field Dibayar dan tombol nominal cepat hanya tampil untuk metode tunai.
  function aturTampilanTunai() {
    var form = document.getElementById("form-bayar");
    if (!form) {
      return;
    }
    var terpilih = form.querySelector("input[name='metode_bayar']:checked");
    var tunai = !terpilih || terpilih.value === "tunai";
    form.querySelectorAll(".khusus-tunai").forEach(function (el) {
      el.hidden = !tunai;
    });
  }

  document.addEventListener("change", function (event) {
    if (event.target.name === "metode_bayar") {
      aturTampilanTunai();
    }
  });

  // #form-bayar tidak pernah dikirim sebagai form biasa; isinya dibawa oleh
  // htmx lewat hx-include. Cegah Enter di field diskon/dibayar memuat ulang halaman.
  document.addEventListener("submit", function (event) {
    if (event.target.id === "form-bayar") {
      event.preventDefault();
    }
  });

  document.addEventListener("DOMContentLoaded", function () {
    aturTampilanTunai();
    var cari = kotakCari();
    if (cari) {
      cari.focus();
    }
  });

  // Pintasan keyboard: F2 fokus ke kotak cari, F9 bayar, Esc kosongkan kotak cari.
  document.addEventListener("keydown", function (event) {
    var cari = kotakCari();
    if (!cari) {
      return; // bukan di layar kasir
    }
    if (event.key === "F2") {
      event.preventDefault();
      cari.focus();
      cari.select();
    } else if (event.key === "F9") {
      event.preventDefault();
      var bayar = document.getElementById("tombol-bayar");
      if (bayar && !bayar.disabled) {
        bayar.click();
      }
    } else if (event.key === "Escape") {
      cari.value = "";
      cari.focus();
      var hasil = document.getElementById("hasil-cari");
      if (hasil) {
        hasil.innerHTML = "";
      }
    }
  });

  // Setelah setiap swap htmx, fokus kembali ke kotak cari, kecuali kasir
  // sedang mengetik di form bayar (diskon atau dibayar).
  document.addEventListener("htmx:afterSwap", function (event) {
    var cari = kotakCari();
    if (!cari) {
      return;
    }
    var detail = event.detail;
    var asal = detail.requestConfig ? detail.requestConfig.elt : null;
    // Scan berhasil: respons diarahkan ke #keranjang, kosongkan kotak cari.
    if (asal && asal.id === "form-scan" && detail.target && detail.target.id === "keranjang") {
      cari.value = "";
      var hasil = document.getElementById("hasil-cari");
      if (hasil) {
        hasil.innerHTML = "";
      }
    }
    var formBayar = document.getElementById("form-bayar");
    if (formBayar && formBayar.contains(document.activeElement)) {
      return;
    }
    cari.focus();
  });
})();
