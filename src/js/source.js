/**
 * Source video: loading, preview (native playback or ffmpeg frames) and seeking.
 */

import { api } from './api.js';
import { $ } from './dom.js';
import * as fmt from './format.js';
import { setIcon } from './icons.js';
import { t } from './i18n.js';

const PLAYBACK_TIMEOUT_MS = 4000;

const els = {
    screen: $('screen'),
    empty: $('screen-empty'),
    video: $('movie'),
    still: $('still'),
    tag: $('tag'),
    play: $('play'),
    now: $('now'),
    seek: $('seek'),
    end: $('end'),
    sound: $('sound'),
    full: $('full'),
    thumb: $('thumb'),
    filename: $('filename'),
    meta: $('meta'),
};

/** Currently loaded video; `mode` is `pending`, `video` or `frames`. */
export const source = { path: null, info: null, mode: null };

const changeListeners = new Set();
const timeListeners = new Set();
let notify = () => {};
let playbackTimer = 0;

/**
 * @param {(source: Object) => void} callback - Called after a new video is loaded.
 */
export function onSourceChange(callback) {
    changeListeners.add(callback);
}

/**
 * @param {(seconds: number) => void} callback - Called when the preview position changes.
 */
export function onTimeChange(callback) {
    timeListeners.add(callback);
}

/** @returns {number} Preview position in seconds. */
export function currentTime() {
    return Number(els.seek.value);
}

function renderTime() {
    const max = Number(els.seek.max) || 0;
    els.now.textContent = fmt.clock(currentTime());
    els.end.textContent = fmt.clock(max);
    els.seek.style.setProperty('--fill', `${max ? (currentTime() / max) * 100 : 0}%`);
    for (const callback of timeListeners) callback(currentTime());
}

/* ===== Frame preview, for formats the webview cannot play ===== */

const frames = { busy: false, queued: null, url: null };

async function showFrame(at) {
    if (frames.busy) {
        frames.queued = at;
        return;
    }
    frames.busy = true;
    const path = source.path;
    try {
        const blob = await api.previewFrame(path, at);
        if (path === source.path && source.mode === 'frames') {
            const url = URL.createObjectURL(blob);
            els.still.src = url;
            if (frames.url) URL.revokeObjectURL(frames.url);
            frames.url = url;
        }
    } catch (error) {
        console.warn('Preview frame failed', error);
    } finally {
        frames.busy = false;
        if (frames.queued != null) {
            const next = frames.queued;
            frames.queued = null;
            showFrame(next);
        }
    }
}

function useFrames() {
    clearTimeout(playbackTimer);
    source.mode = 'frames';
    els.video.removeAttribute('src');
    els.video.load();
    els.video.hidden = true;
    els.still.hidden = false;
    els.play.disabled = true;
    els.play.title = t('player.framesOnly');
    els.sound.hidden = true;
    els.tag.textContent = fmt.joined(els.tag.textContent, t('player.previewTag'));
    showFrame(currentTime());
}

function useVideo() {
    clearTimeout(playbackTimer);
    source.mode = 'video';
    els.video.currentTime = currentTime();
    els.play.disabled = false;
    els.play.title = '';
    els.sound.hidden = false;
}

els.video.addEventListener('loadedmetadata', () => {
    if (source.mode !== 'pending') return;
    if (els.video.videoWidth > 0) useVideo();
    else useFrames();
});
els.video.addEventListener('error', () => {
    if (source.mode === 'pending' || source.mode === 'video') useFrames();
});
els.video.addEventListener('timeupdate', () => {
    if (source.mode !== 'video') return;
    els.seek.value = els.video.currentTime;
    renderTime();
});
els.video.addEventListener('play', () => setIcon(els.play, 'pause', t('player.pause')));
els.video.addEventListener('pause', () => setIcon(els.play, 'play', t('player.play')));

/* ===== Loading ===== */

async function loadThumbnail(path, duration) {
    try {
        const blob = await api.previewFrame(path, Math.min((duration ?? 0) * 0.1, 10));
        if (path !== source.path) return;
        const img = document.createElement('img');
        img.alt = '';
        img.src = URL.createObjectURL(blob);
        img.addEventListener('load', () => URL.revokeObjectURL(img.src), { once: true });
        els.thumb.replaceChildren(img);
    } catch {
        els.thumb.replaceChildren();
    }
}

/**
 * Opens `path` as the source video.
 * @param {string} path
 * @returns {Promise<boolean>} Whether the video could be read.
 */
export async function loadSource(path) {
    let info;
    try {
        info = await api.openMedia(path);
    } catch (error) {
        notify(String(error));
        return false;
    }

    pause();
    Object.assign(source, { path, info, mode: 'pending' });
    const duration = info.durationSeconds ?? 0;

    els.empty.hidden = true;
    els.filename.textContent = info.filename;
    els.filename.title = path;
    els.meta.textContent = fmt.joined(fmt.dimensions(info.width, info.height), fmt.fps(info.fps), fmt.size(info.sizeBytes));
    els.tag.textContent = fmt.joined(fmt.codecName(info.videoCodec), fmt.resolutionLabel(info.height));
    els.tag.hidden = false;
    els.seek.max = duration;
    els.seek.value = 0;
    els.seek.disabled = duration <= 0;
    els.play.disabled = true;
    els.still.hidden = true;
    els.still.removeAttribute('src');
    renderTime();
    if (info.streamUrl) {
        els.video.hidden = false;
        els.video.src = info.streamUrl;
        playbackTimer = setTimeout(() => source.mode === 'pending' && useFrames(), PLAYBACK_TIMEOUT_MS);
    } else {
        useFrames();
    }
    loadThumbnail(path, duration);

    for (const callback of changeListeners) callback(source);
    return true;
}

/** Pauses native playback, if any. */
export function pause() {
    if (!els.video.paused) els.video.pause();
}

function togglePlay() {
    if (source.mode !== 'video') return;
    if (els.video.paused) {
        if (els.video.ended) els.video.currentTime = 0;
        els.video.play().catch(() => notify(t('player.cannotPlay')));
    } else {
        els.video.pause();
    }
}

function seekBy(seconds) {
    if (!source.path) return;
    els.seek.value = Math.min(Number(els.seek.max), Math.max(0, currentTime() + seconds));
    els.seek.dispatchEvent(new Event('input'));
}

/**
 * Wires the preview controls.
 * @param {Object} options
 * @param {(message: string) => void} options.toast - Shows a short notice.
 * @param {() => void} options.pick - Opens the file picker.
 */
export function setupSource({ toast, pick }) {
    notify = toast;
    els.play.addEventListener('click', togglePlay);
    els.seek.addEventListener('input', () => {
        if (source.mode === 'video') els.video.currentTime = currentTime();
        else if (source.mode === 'frames') showFrame(currentTime());
        renderTime();
    });
    els.sound.addEventListener('click', () => {
        els.video.muted = !els.video.muted;
        setIcon(els.sound, els.video.muted ? 'mute' : 'sound', t(els.video.muted ? 'player.unmute' : 'player.mute'));
    });
    els.full.addEventListener('click', async () => {
        try {
            if (document.fullscreenElement) await document.exitFullscreen();
            else await els.screen.requestFullscreen();
        } catch {
            notify(t('player.fullscreenUnavailable'));
        }
    });
    els.screen.addEventListener('click', (event) => {
        if (event.target.closest('#screen-empty')) pick();
        else togglePlay();
    });
    document.addEventListener('keydown', (event) => {
        if (event.target.closest('input, select, textarea, button, dialog') || event.repeat) return;
        if (event.key === ' ') {
            event.preventDefault();
            togglePlay();
        } else if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
            seekBy(event.key === 'ArrowLeft' ? -5 : 5);
        }
    });
    renderTime();
}
