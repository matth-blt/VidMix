/**
 * Localized formatting of the raw values sent by the Rust side.
 */

import { entry, locale, t } from './i18n.js';

const number = (digits) => new Intl.NumberFormat(locale, { maximumFractionDigits: digits });
const ONE = number(1);
const TWO = number(2);
const ZERO = number(0);

/**
 * @param {number} seconds
 * @returns {string} `mm:ss`, or `h:mm:ss` past one hour.
 */
export function clock(seconds) {
    const total = Math.max(0, Math.floor(seconds || 0));
    const [h, m, s] = [Math.floor(total / 3600), Math.floor((total % 3600) / 60), total % 60];
    const pad = (value) => String(value).padStart(2, '0');
    return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/**
 * @param {?number} bytes
 * @returns {string} Size in decimal units, e.g. `428 MB`.
 */
export function size(bytes) {
    if (bytes == null) return '';
    const [b, kb, mb, gb] = entry('unit.bytes');
    if (bytes >= 1e9) return `${ONE.format(bytes / 1e9)} ${gb}`;
    if (bytes >= 1e6) return `${ZERO.format(bytes / 1e6)} ${mb}`;
    if (bytes >= 1e3) return `${ZERO.format(bytes / 1e3)} ${kb}`;
    return `${bytes} ${b}`;
}

/**
 * @param {?number} bytesPerSecond
 * @returns {string} Transfer rate, e.g. `2.1 MB/s`.
 */
export function rate(bytesPerSecond) {
    if (bytesPerSecond == null) return '';
    const [, kb, mb] = entry('unit.bytes');
    return bytesPerSecond >= 1e6 ? `${ONE.format(bytesPerSecond / 1e6)} ${mb}/s` : `${ZERO.format(bytesPerSecond / 1e3)} ${kb}/s`;
}

/**
 * @param {?number} fps
 * @returns {string} Frame rate, e.g. `29.97 fps`.
 */
export function fps(fps) {
    return fps == null ? '' : t('unit.fps', { value: TWO.format(fps) });
}

/**
 * @param {?number} bitsPerSecond
 * @returns {string} Bitrate, e.g. `8.2 Mb/s`.
 */
export function bitrate(bitsPerSecond) {
    if (bitsPerSecond == null) return '';
    const [kbps, mbps] = entry('unit.bits');
    return bitsPerSecond >= 1e6 ? `${ONE.format(bitsPerSecond / 1e6)} ${mbps}` : `${ZERO.format(bitsPerSecond / 1e3)} ${kbps}`;
}

/**
 * @param {?number} seconds
 * @returns {string} Remaining time, e.g. `1 min 05 s left`.
 */
export function eta(seconds) {
    if (seconds == null || !Number.isFinite(seconds)) return '';
    const total = Math.round(seconds);
    const pad = (value) => String(value).padStart(2, '0');
    let time = `${total} s`;
    if (total >= 3600) time = `${Math.floor(total / 3600)} h ${pad(Math.floor((total % 3600) / 60))} min`;
    else if (total >= 60) time = `${Math.floor(total / 60)} min ${pad(total % 60)} s`;
    return t('unit.left', { time });
}

/**
 * @param {?number} speed - Processing speed relative to real time.
 * @returns {string} e.g. `1,52×`.
 */
export function speed(speed) {
    return speed == null ? '' : `${TWO.format(speed)}×`;
}

/**
 * @param {?number} width
 * @param {?number} height
 * @returns {string} e.g. `3840 × 2160`.
 */
export function dimensions(width, height) {
    return width && height ? `${width} × ${height}` : '';
}

/**
 * @param {?number} height
 * @returns {string} Short resolution label, e.g. `4K` or `1080p`.
 */
export function resolutionLabel(height) {
    if (!height) return '';
    if (height >= 2160) return '4K';
    return `${height}p`;
}

/**
 * @param {?string} codec - ffprobe codec name.
 * @returns {string} Display name, e.g. `H.264`.
 */
export function codecName(codec) {
    const names = { h264: 'H.264', hevc: 'H.265', av1: 'AV1', vp9: 'VP9', vp8: 'VP8', prores: 'ProRes', ffv1: 'FFV1', mpeg4: 'MPEG-4', aac: 'AAC', opus: 'Opus', mp3: 'MP3', flac: 'FLAC', ac3: 'AC-3', eac3: 'E-AC-3', vorbis: 'Vorbis', alac: 'ALAC' };
    if (!codec) return '';
    return names[codec] ?? (codec.startsWith('pcm_') ? 'PCM' : codec.toUpperCase());
}

/**
 * @param {?number} channels
 * @returns {string} e.g. `stereo`.
 */
export function channels(channels) {
    if (!channels) return '';
    const names = entry('unit.channels');
    return names[channels] ?? names.other.replace('{count}', channels);
}

/**
 * Joins the non-empty parts with a middle dot.
 * @param {...string} parts
 * @returns {string}
 */
export function joined(...parts) {
    return parts.filter(Boolean).join(' · ');
}
