// node states.cjs <drawings> <out> [scale]: what a person sees in each state of Send, Save and a tick, in looks a and b.
// <drawings> is a directory that shoot.cjs wrote.
const { chromium } = require('playwright');
const { mkdirSync } = require('fs');
const [from, out, scale = '1'] = process.argv.slice(2);
mkdirSync(out, { recursive: true });

const OFFLINE = 'Offline. Your changes are kept on this device and go when the connection is back.';
const TRYING = 'Not saved yet. Still trying.';
const NOT_YOURS = 'Only the people of this box may change it.';
const unfit = (why) => `const save = document.querySelector('.sheet-foot .main'); save.setAttribute('aria-disabled', 'true'); save.insertAdjacentHTML('beforeend', '<span class="why">${why}</span>');`;
const bubble = (under = '') => `const f = document.querySelector('.write input'); f.value = '';
  document.querySelector('.write .main').setAttribute('aria-disabled', 'true');
  document.querySelector('.write .main').setAttribute('aria-description', 'Write a message first');
  const last = document.querySelector('.said').lastElementChild; last.classList.remove('last');
  document.querySelector('.said').insertAdjacentHTML('beforeend', '<p class="bubble mine last">I will be hungry</p>${under}');`;
const saved = (facts = '<span>20 min</span><span>Breakfast</span><span>Quick</span>') => `document.querySelector('.facts').innerHTML = '${facts}';`;
const line = (words) => `document.body.insertAdjacentHTML('beforeend', '<p class="line" role="status">${words}</p>');`;
const ticked = `document.querySelector('.checkbox[aria-checked="false"]').setAttribute('aria-checked', 'true');`;
const twenty = `document.querySelector('#m').value = '20';`;

const states = {
  'send-1-before': ['talk', ''],
  'send-2-tapped': ['talk', '', '.write .main'],
  'send-3-sent': ['talk', bubble()],
  'send-4-ten-seconds': ['talk', bubble(`<p class="late">${TRYING}</p>`)],
  'send-5-kept': ['talk', bubble() + line(OFFLINE)],
  'send-6-refused': ['talk', bubble(`<div class="told refused"><p>Too many messages at once. Wait a minute.</p><button class="tap button end">Try again</button></div>`)],
  'save-1-before': ['form', twenty],
  'save-2-tapped': ['form', twenty, '.sheet-foot .main'],
  'save-3-no-title': ['form', `document.querySelector('#t').value = ''; ${unfit('Give it a title first')}`],
  'save-4-does-not-fit': ['form', `const m = document.querySelector('#m'); m.value = 'soon'; m.setAttribute('aria-invalid', 'true'); ${unfit('Time is a whole number of minutes')}`],
  'save-5-saved': ['recipe', saved()],
  'save-6-ten-seconds': ['recipe', saved(`<span>${TRYING}</span>`)],
  'save-7-kept': ['recipe', saved() + line(OFFLINE)],
  'save-8-refused': ['recipe', saved(`<span class="refused">${NOT_YOURS}</span>`)],
  'save-9-again': ['form', `${twenty} document.querySelector('.sheet-foot').insertAdjacentHTML('afterbegin', '<p class="field-said">${NOT_YOURS}</p>');`],
  'tick-1-before': ['recipe', ''],
  'tick-2-tapped': ['recipe', '', '.checkbox[aria-checked="false"]'],
  'tick-3-ticked': ['recipe', ticked],
};

(async () => {
  const browser = await chromium.launch();
  await Promise.all(Object.entries(states).flatMap(([state, [screen, change, held]]) => ['a', 'b'].flatMap((look) => ['light', 'dark'].map(async (colorScheme) => {
    const page = await browser.newPage({ viewport: { width: 390, height: 844 }, colorScheme, deviceScaleFactor: +scale });
    await page.goto(`file://${from}/${look}-${screen}-phone-${colorScheme}.html`);
    await page.evaluate(() => document.fonts.ready);
    await page.evaluate(change);
    await page.evaluate(() => scrollTo(0, document.body.scrollHeight * +document.title.endsWith('talk')));
    if (held) {
      await page.locator(held).first().hover();
      await page.mouse.down();
    }
    await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));
    await page.screenshot({ path: `${out}/${look}-${state}-${colorScheme}.png` });
    await page.close();
  }))));
  await browser.close();
})();
