// Countdowns and start lights, bid steppers, filter chips; wasm uploads on the programs page.
(function () {
  [].forEach.call(document.querySelectorAll('.clock[data-cutoff]'), function (el) {
    var cut = Date.parse(el.dataset.cutoff), box = el.closest('.pill, .lights'), L = box ? box.querySelectorAll('.row5 i, .gantry i') : [];
    var tick = function () {
      var t = Math.max(0, Math.floor((cut - Date.now()) / 1000));
      var h = Math.floor(t / 3600), m = Math.floor(t % 3600 / 60), s = t % 60;
      el.textContent = t === 0 ? 'running' : (h > 99 ? Math.floor(h / 24) + 'd ' + (h % 24) + 'h' :
        [h, m, s].map(function (x) { return (x < 10 ? '0' : '') + x; }).join(':'));
      el.classList.toggle('bad', t < 1800); el.classList.toggle('warn', t >= 1800 && t < 7200);
      var on = [86400, 43200, 21600, 7200, 1800].filter(function (x) { return t < x; }).length;
      for (var i = 0; i < L.length; i++) L[i].classList.toggle('on', i < on && t > 0);
    };
    tick();
    setInterval(tick, 1000);
  });
  // Countdown plates (days, hours, minutes, seconds).
  [].forEach.call(document.querySelectorAll('.digits[data-to]'), function (el) {
    var to = Date.parse(el.dataset.to), U = el.querySelectorAll('[data-u]');
    var tick = function () {
      var t = Math.max(0, Math.floor((to - Date.now()) / 1000)), u = {d: Math.floor(t / 86400), h: Math.floor(t % 86400 / 3600), m: Math.floor(t % 3600 / 60), s: t % 60};
      for (var i = 0; i < U.length; i++) U[i].textContent = (u[U[i].dataset.u] < 10 ? '0' : '') + u[U[i].dataset.u];
    };
    tick();
    setInterval(tick, 1000);
  });
  // Bid steppers: -/+ move the amount; the confirm repeats it.
  [].forEach.call(document.querySelectorAll('.step'), function (s) {
    var inp = s.querySelector('input'), f = s.closest('form');
    var sync = function () { [].forEach.call(f.querySelectorAll('.amt'), function (a) { a.textContent = inp.value; }); };
    [].forEach.call(s.querySelectorAll('button[data-d]'), function (b) {
      b.addEventListener('click', function () { inp.value = Math.max(0, (parseInt(inp.value, 10) || 0) + (+b.dataset.d)); sync(); });
    });
    inp.addEventListener('input', sync);
  });
  // Joint bids: your part of the bid, and the partners named in the confirm step.
  [].forEach.call(document.querySelectorAll('.jb-comp'), function (c) {
    var f = c.closest('form'), amt = f.querySelector('.lamt');
    var upd = function () {
      var joint = c.querySelector('input[value=joint]').checked, theirs = 0, names = [];
      [].forEach.call(c.querySelectorAll('.jb-row'), function (r) {
        var s = r.querySelector('select'), v = parseInt(r.querySelector('input').value, 10) || 0;
        if (joint && s.value && v > 0) { theirs += v; names.push(s.options[s.selectedIndex].text + ' (' + v + ')'); }
      });
      c.querySelector('.jb-mine').textContent = (parseInt(amt.value, 10) || 0) - theirs;
      c.querySelector('.jb-theirs').textContent = theirs;
      f.querySelector('.jb-with').textContent = names.length ? ', with ' + names.join(' and ') : '';
    };
    ['input', 'change', 'click'].forEach(function (ev) { f.addEventListener(ev, upd); });
  });
  [].forEach.call(document.querySelectorAll('.cf .no'), function (b) { b.addEventListener('click', function () { b.closest('details').open = false; }); });
  // Filter chips: show the rows of one kind.
  [].forEach.call(document.querySelectorAll('[data-filter]'), function (g) {
    var list = document.querySelector(g.dataset.filter);
    [].forEach.call(g.querySelectorAll('button'), function (b) {
      b.addEventListener('click', function () {
        [].forEach.call(g.querySelectorAll('button'), function (x) { x.setAttribute('aria-pressed', x === b); });
        [].forEach.call(list.querySelectorAll('[data-cat]'), function (c) { c.hidden = b.dataset.f !== 'all' && c.dataset.cat !== b.dataset.f; });
      });
    });
  });
  // The season track opens at today on a narrow screen.
  var tr = document.querySelector('.track[data-you]');
  if (tr) { var w = tr.parentNode; w.scrollLeft = tr.dataset.you / 1200 * w.scrollWidth - w.clientWidth / 3; }
  [].forEach.call(document.querySelectorAll('form.drop'), function (f) {
    var input = f.querySelector('input[type=file]'), msg = f.querySelector('.up-msg');
    var send = function (file) {
      if (!file) return;
      var note = f.querySelector('.note-in').value, kind = f.dataset.kind;
      var q = 'kind=' + kind + '&' + (kind === 'settlement' ? 'name=' : 'note=') + encodeURIComponent(note);
      msg.className = 'up-msg small'; msg.textContent = 'Uploading ' + file.name + '…';
      fetch('/programs/upload?' + q, {method: 'POST', body: file, credentials: 'same-origin',
        headers: {'Content-Type': 'application/wasm'}})
        .then(function (r) { return r.json().catch(function () { return {ok: r.ok}; }).then(function (j) { return [r, j]; }); })
        .then(function (x) {
          if (x[0].redirected) { msg.className = 'up-msg small bad'; msg.textContent = 'Your session ended; log in again and retry.'; return; }
          if (x[0].ok && x[1].ok) { msg.className = 'up-msg small ok'; msg.textContent = x[1].msg; setTimeout(function () { location.reload(); }, 900); }
          else { msg.className = 'up-msg small bad'; msg.textContent = 'Rejected: ' + (x[1].msg || 'try again.'); }
        })
        .catch(function () { msg.className = 'up-msg small bad'; msg.textContent = 'The upload failed; try again.'; });
    };
    input.addEventListener('change', function () { send(input.files[0]); });
    f.addEventListener('dragover', function (ev) { ev.preventDefault(); f.classList.add('over'); });
    f.addEventListener('dragleave', function () { f.classList.remove('over'); });
    f.addEventListener('drop', function (ev) { ev.preventDefault(); f.classList.remove('over'); send(ev.dataTransfer.files[0]); });
    f.addEventListener('submit', function (ev) { ev.preventDefault(); });
  });
  // Pages with something in line refresh themselves until it finishes.
  if (document.querySelector('.warn') && /queued|running/.test(document.body.textContent) && location.pathname === '/programs') {
    setTimeout(function () { location.reload(); }, 5000);
  }
  // A refusal lands where the student is looking, and the form they filled comes back.
  var flash = document.getElementById('flash');
  if (flash) { flash.scrollIntoView({block: 'center'}); flash.focus({preventScroll: true}); }
  try {
    var saved = sessionStorage.getItem('a4form');
    if (saved) {
      sessionStorage.removeItem('a4form');
      var d = JSON.parse(saved);
      if (flash && flash.classList.contains('bad') && d.path === location.pathname) {
        var f = document.querySelector('form[action="' + d.action + '"]');
        if (f) Object.keys(d.v).forEach(function (k) {
          var el = f.elements[k];
          if (!el || el.type === 'hidden') return;
          if (el.type === 'radio' || el.length && el[0] && el[0].type === 'radio') {
            var r = f.querySelector('[name="' + k + '"][value="' + d.v[k] + '"]'); if (r) r.checked = true;
          } else el.value = d.v[k];
        });
        if (f) f.dispatchEvent(new Event('change'));
      }
    }
  } catch (e) {}
  // One click, one submit; and remember what was typed in case it is refused.
  [].forEach.call(document.querySelectorAll('form[method=post]'), function (f) {
    f.addEventListener('submit', function () {
      try {
        var v = {};
        [].forEach.call(f.elements, function (el) { if (el.name && el.type !== 'password' && el.type !== 'submit' && (el.type !== 'radio' || el.checked)) v[el.name] = el.value; });
        if (Object.keys(v).length > 2) sessionStorage.setItem('a4form', JSON.stringify({path: location.pathname, action: f.getAttribute('action'), v: v}));
      } catch (e) {}
      setTimeout(function () { [].forEach.call(f.querySelectorAll('button'), function (b) { b.disabled = true; }); }, 0);
    });
  });
  window.addEventListener('pageshow', function () { [].forEach.call(document.querySelectorAll('form button[disabled]'), function (b) { b.disabled = false; }); });
  // Chat: pull new messages every 15 s without reloading the page, with the conversation list and the menu's dots.
  var msgs = document.querySelector('.msgs');
  if (msgs && location.pathname === '/chat') {
    setInterval(function () {
      fetch(location.href, {credentials: 'same-origin'}).then(function (r) { return r.text(); }).then(function (t) {
        var d = new DOMParser().parseFromString(t, 'text/html');
        ['.chan', 'nav.links'].forEach(function (q) {
          var a = document.querySelector(q), b = d.querySelector(q);
          if (a && b && a.innerHTML !== b.innerHTML) a.innerHTML = b.innerHTML;
        });
        var m = d.querySelector('.msgs');
        if (m && m.innerHTML !== msgs.innerHTML) { msgs.innerHTML = m.innerHTML; msgs.scrollTop = msgs.scrollHeight; }
      });
    }, 15000);
  }
})();

// A program log opens on its newest lines.
document.querySelectorAll(".logbox").forEach(b => { b.scrollTop = b.scrollHeight; });
