/**
 * Extract panel: one frame at the preview position, or every frame.
 */

import { $, fileName } from './dom.js';
import * as fmt from './format.js';
import { outputDir } from './output.js';
import { currentTime, onSourceChange, onTimeChange, source } from './source.js';
import { locale, t } from './i18n.js';

const els = { img: $('img'), mode: $('mode'), where: $('where'), extract: $('extract') };
const integer = new Intl.NumberFormat(locale);

function allFrames() {
    return els.mode.value === 'all';
}

function render() {
    const duration = source.info?.durationSeconds ?? 0;
    if (allFrames()) {
        const count = source.info?.fps && duration ? Math.round(source.info.fps * duration) : null;
        els.where.textContent = fmt.joined(t('frames.whole', { time: fmt.clock(duration) }), count ? t('frames.count', { count: integer.format(count) }) : '');
    } else {
        els.where.textContent = t('frames.position', { time: fmt.clock(currentTime()) });
    }
    els.extract.textContent = t(allFrames() ? 'frames.extractAll' : 'frames.extractOne');
}

/**
 * @param {Object} ctx
 * @param {(job: Object) => void} ctx.enqueue
 * @param {(message: string) => void} ctx.toast
 */
export function setupFrames({ enqueue, toast }) {
    els.mode.addEventListener('change', render);
    onTimeChange(() => {
        if (!allFrames()) render();
    });
    onSourceChange(render);

    els.extract.addEventListener('click', () => {
        if (!source.path) {
            toast(t('source.importFirst'));
            return;
        }
        enqueue({
            kind: 'extract',
            name: fileName(source.path),
            desc: fmt.joined(els.img.value, els.where.textContent),
            request: {
                inputPath: source.path,
                outputDir: outputDir(),
                format: els.img.value,
                at: allFrames() ? null : currentTime(),
            },
        });
    });

    render();
}
