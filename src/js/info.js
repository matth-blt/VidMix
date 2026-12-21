/**
 * Media info panel.
 */

import { $, h } from './dom.js';
import * as fmt from './format.js';
import { onSourceChange, source } from './source.js';
import { locale, t } from './i18n.js';

const els = { data: $('data'), copy: $('copy') };

function rows(info) {
    const sampleRate = info.sampleRate ? `${new Intl.NumberFormat(locale).format(info.sampleRate)} Hz` : '';
    return [
        [t('info.file'), info.filename],
        [t('info.duration'), info.durationSeconds ? fmt.clock(info.durationSeconds) : ''],
        [t('info.resolution'), fmt.dimensions(info.width, info.height)],
        [t('info.fps'), fmt.fps(info.fps)],
        [t('info.videoCodec'), fmt.joined(fmt.codecName(info.videoCodec), info.videoProfile ?? '')],
        [t('info.pixels'), info.pixelFormat ?? ''],
        [t('info.colorSpace'), info.colorSpace ?? ''],
        [t('info.bitrate'), fmt.bitrate(info.bitrate)],
        [t('info.size'), fmt.size(info.sizeBytes)],
        [t('info.audio'), info.audioCodec ? fmt.joined(fmt.codecName(info.audioCodec), fmt.channels(info.audioChannels), sampleRate) : t('info.noAudio')],
    ].filter(([, value]) => value);
}

function render() {
    if (!source.info) {
        els.data.replaceChildren(h('p.empty', { text: t('player.empty') }));
        els.copy.disabled = true;
        return;
    }
    els.data.replaceChildren(...rows(source.info).map(([label, value]) => h('div.row.between', {}, h('span', { text: label }), h('b', { text: value }))));
    els.copy.disabled = false;
}

async function copy(text) {
    try {
        await navigator.clipboard.writeText(text);
    } catch {
        const area = h('textarea', { value: text });
        document.body.append(area);
        area.select();
        const copied = document.execCommand('copy');
        area.remove();
        if (!copied) throw new Error('clipboard unavailable');
    }
}

/**
 * @param {Object} ctx
 * @param {(message: string) => void} ctx.toast
 */
export function setupInfo({ toast }) {
    onSourceChange(render);
    els.copy.addEventListener('click', async () => {
        try {
            await copy(rows(source.info).map((row) => row.join(' : ')).join('\n'));
            toast(t('info.copied'));
        } catch {
            toast(t('info.copyFailed'));
        }
    });
    render();
}
