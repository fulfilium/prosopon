// node shoot.cjs <out> [scale]: every screen in every look, on a phone and wide, light and dark.
const { chromium } = require('playwright');
const { mkdirSync } = require('fs');
const [out, scale = '1', only = ''] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
(async () => {
  const browser = await chromium.launch();
  const jobs = [];
  for (const look of ['today', 'a', 'b', 'c']) for (const screen of ['list', 'recipe', 'form', 'talk'])
    for (const [size, viewport] of [['phone', { width: 390, height: 844 }], ['wide', { width: 1280, height: 800 }]])
      for (const colorScheme of ['light', 'dark']) jobs.push({ look, screen, size, viewport, colorScheme });
  await Promise.all(jobs.filter((j) => `${j.look}-${j.screen}-${j.size}-${j.colorScheme}`.match(only)).map(async ({ look, screen, size, viewport, colorScheme }) => {
    const page = await browser.newPage({ viewport, colorScheme, deviceScaleFactor: +scale });
    const css = (look === 'today' ? ['../../web/src/prosopon/tokens.css', '../../web/src/prosopon/components.css', 'screens/today/page.css'] : ['fonts.css', `${look}.css`, 'parts.css']).map((f) => `<link rel="stylesheet" href="file://${__dirname}/${f}">`).join('');
    const { readFileSync, writeFileSync } = require('fs');
    const file = `${out}/${look}-${screen}-${size}-${colorScheme}`;
    writeFileSync(`${file}.html`, `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>${look} ${screen}</title>${css}<body>${readFileSync(`${__dirname}/screens/${look === 'today' ? 'today/' : ''}${screen}.html`)}`);
    await page.goto(`file://${file}.html`);
    await page.evaluate(() => document.fonts.ready);
    await page.evaluate(() => scrollTo(0, document.body.scrollHeight * +document.title.endsWith('talk')));
    await page.screenshot({ path: `${file}.png` });
    await page.close();
  }));
  await browser.close();
})();
