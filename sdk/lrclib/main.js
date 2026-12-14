// One public, anonymous GET. No account, library scan or audio upload.
const t = input.track;
const norm = s => String(s || "").normalize("NFKC").trim().toLowerCase().replace(/\s+/g," ");
if (!t || !norm(t.artist) || !norm(t.title) || !(t.seconds > 0 && t.seconds <= 3600)) return {};
if (!input.response) {
    const query = "track_name=" + encodeURIComponent(t.title) + "&artist_name=" + encodeURIComponent(t.artist);
    const path = norm(t.album)
        ? "/api/get?" + query + "&album_name=" + encodeURIComponent(t.album) + "&duration=" + Math.round(t.seconds)
        : "/api/search?" + query;
    return {request:{domain:"lrclib.net",path}};
}
const payload = JSON.parse(input.response);
const found = (Array.isArray(payload) ? payload : [payload]).filter(x =>
    x && !x.instrumental && typeof x.syncedLyrics === "string" &&
    norm(x.trackName) === norm(t.title) && norm(x.artistName) === norm(t.artist) &&
    Number.isFinite(x.duration) && Math.abs(x.duration - t.seconds) <= 2.0 &&
    /\[\d{1,3}:\d{2}/.test(x.syncedLyrics)
);
found.sort((a,b) => Math.abs(a.duration - t.seconds) - Math.abs(b.duration - t.seconds));
if (!found.length || (found.length>1 && found[0].duration === found[1].duration &&
    found[0].syncedLyrics !== found[1].syncedLyrics)) return {};
return {lyric:found[0].syncedLyrics};
