/**
 * Encoder panel: export settings and job creation.
 */

import { $, fileStem, segments } from './dom.js';
import * as fmt from './format.js';
import { outputDir } from './output.js';
import { onSourceChange, source } from './source.js';
import { t } from './i18n.js';

const CODECS = {
    mp4: [['h264', 'H.264'], ['h265', 'H.265'], ['av1', 'AV1']],
    mkv: [['h264', 'H.264'], ['h265', 'H.265'], ['av1', 'AV1'], ['vp9', 'VP9'], ['ffv1', t('encode.lossless')]],
    mov: [['prores', 'ProRes 4444'], ['h264', 'H.264'], ['h265', 'H.265']],
    webm: [['vp9', 'VP9'], ['av1', 'AV1']],
};
const FIXED_QUALITY = ['ffv1', 'prores'];

const els = {
    format: $('format'),
    codec: $('codec'),
    res: $('res'),
    qualityField: $('quality-field'),
    fps: $('fps'),
    audio: $('audio'),
    advanced: $('advanced'),
    out: $('out'),
    start: $('start'),
    reset: $('reset'),
};

const quality = segments($('quality'));

function outputName() {
    return `${source.path ? fileStem(source.path) : t('encode.defaultName')}_export.${els.format.value}`;
}

function renderOutput() {
    els.out.textContent = outputName();
    els.out.title = els.out.textContent;
}

function renderQuality() {
    els.qualityField.hidden = FIXED_QUALITY.includes(els.codec.value);
}

function renderCodecs() {
    const previous = els.codec.value;
    const options = CODECS[els.format.value].map(([value, label]) => new Option(label, value));
    els.codec.replaceChildren(...options);
    if (options.some((option) => option.value === previous)) els.codec.value = previous;
    renderQuality();
    renderOutput();
}

/**
 * @param {Object} ctx
 * @param {(job: Object) => void} ctx.enqueue
 * @param {(message: string) => void} ctx.toast
 */
export function setupEncode({ enqueue, toast }) {
    els.format.addEventListener('change', renderCodecs);
    els.codec.addEventListener('change', renderQuality);
    els.reset.addEventListener('click', () => {
        for (const select of [els.format, els.res, els.fps]) select.selectedIndex = 0;
        els.audio.checked = true;
        els.advanced.open = false;
        quality.select('balanced');
        renderCodecs();
        toast(t('encode.resetDone'));
    });

    els.start.addEventListener('click', () => {
        if (!source.path) {
            toast(t('source.importFirst'));
            return;
        }
        const container = els.format.value;
        const codecLabel = els.codec.selectedOptions[0].text;
        enqueue({
            kind: 'encode',
            name: outputName(),
            desc: fmt.joined(
                codecLabel,
                els.res.value ? els.res.selectedOptions[0].text : '',
                els.qualityField.hidden ? '' : quality.label(),
                els.fps.value ? els.fps.selectedOptions[0].text : '',
                els.audio.checked ? '' : t('encode.noAudio'),
            ),
            request: {
                inputPath: source.path,
                outputDir: outputDir(),
                outputName: fileStem(outputName()),
                container,
                codec: els.codec.value,
                quality: quality.value(),
                height: els.res.value ? Number(els.res.value) : null,
                fps: els.fps.value ? Number(els.fps.value) : null,
                keepAudio: els.audio.checked,
            },
        });
    });

    for (const option of els.fps.options) {
        if (option.value) option.textContent = fmt.fps(Number(option.value));
    }
    onSourceChange(renderOutput);
    renderCodecs();
}
