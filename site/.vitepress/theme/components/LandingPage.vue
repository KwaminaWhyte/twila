<script setup lang="ts">
import settings from '../../../site.config.json'
import CodeWindow from './CodeWindow.vue'
import InstallCommand from './InstallCommand.vue'
import Wordmark from './Wordmark.vue'

const apps = [
  { name: 'Ridge Bank', image: 'bank-branches', height: 848, link: '/examples/ridge-bank', text: 'Mobile bank: transfers, cards, charts, push, a map of branches.', alt: 'A map of Accra with four branch pins and the nearest branch below' },
  { name: 'Tearaway', image: 'tearaway-decorate', height: 848, link: '/examples/tearaway', text: 'Calendar with drawing, a camera and cut-out stickers.', alt: 'A calendar page for 12 December decorated with stickers and tape' },
  { name: 'News', image: 'news-story', height: 848, link: '/examples/news', text: 'Paged stories, with article HTML shown as native text.', alt: 'A news story with a headline, a quotation and a link' },
  { name: 'Dodge', image: 'dodge-menu', height: 614, link: '/examples/dodge', text: 'Game on a GPU canvas, with a native menu and store.', alt: 'Dodge’s menu: the title, the best time, and Play and Store buttons' }
]
const notes = [
  ['stored state', 'Saved on the device with atomic writes and restored at launch.', '/docs/state'],
  ['$todos', 'A binding. The checkbox in a row edits the item in the list.', '/docs/bindings'],
  ['test', 'Launches the app, types and taps. Runs without a phone, or on one.', '/docs/tests'],
  ['! HttpError', 'This function can fail. Leaving the error unhandled doesn’t compile.', '/docs/errors'],
  ['match', 'Draws each payment status. Leaving one out doesn’t compile either.', '/docs/match']
]
const measured = [
  ['APK size, arm64', '3.9 MiB', '19.5 MiB', '14.2-15.5 MiB'],
  ['Cold start to content, counter', '142 ms', '180 ms', '204 ms'],
  ['Memory, 10,000-row list', '29 MiB', '71 MiB', '58 MiB'],
  ['CPU, chat with a message a second', '0.83 %', '3.25 %', '0.75 %'],
  ['Late frames, flinging the list', '4.8 %', '0 %', '0 %']
]
</script>

<template>
  <div class="landing">
    <main>
      <section class="hero" aria-labelledby="hero-title">
        <div class="shell hero-grid">
          <div class="hero-copy">
            <h1 id="hero-title">{{ settings.tagline }}</h1>
            <p>{{ settings.name }} compiles ahead of time to native code. <code>Button</code> is a <code>UIButton</code> on iOS and a Material button on Android. There’s no JavaScript and no WebView.</p>
            <div class="actions"><a class="button primary" href="/docs/quick-start">Get started</a><a class="button" :href="settings.githubUrl">GitHub</a></div>
            <InstallCommand />
            <p class="hero-status">{{ settings.status.summary }} It’s early: expect changes between releases.</p>
          </div>
          <div class="hero-shots">
            <img src="/examples/bank-home.webp" alt="Ridge Bank’s home tab: a balance card, shortcuts and a spending chart" width="390" height="848">
            <img src="/examples/tearaway-month.webp" alt="Tearaway’s month view: December 2026 with a small drawing on each day" width="390" height="848">
          </div>
        </div>
      </section>

      <section class="shell section two-columns" aria-labelledby="counter-title">
        <div>
          <h2 id="counter-title">A complete app</h2>
          <p>When <code>count</code> changes, {{ settings.name }} updates the one label that reads it. The compiler works out which views read what, so there’s no virtual DOM to compare.</p>
          <p>The picture is this app on the iOS simulator, plus the Reset button from the <a href="/examples/counter">full example</a>.</p>
          <img class="shot counter-shot" src="/examples/counter.webp" alt="Tapped 3 times, with a Tap me button and a Reset link" width="390" height="246" loading="lazy">
        </div>
        <CodeWindow label="counter.twl"><slot name="counter" /></CodeWindow>
      </section>

      <section class="shell section" aria-labelledby="try-title">
        <h2 id="try-title">Try it</h2>
        <p>You need the CLI and a clone of <a :href="settings.githubUrl">the repository</a>, which has the examples. The preview reloads when you save and keeps its state.</p>
        <dl class="commands">
          <div><dt><code>twila dev --web examples/counter.twl</code></dt><dd>Preview in the browser. Use <code>--android</code> or <code>--ios</code> for a phone.</dd></div>
          <div><dt><code>twila test examples/counter.twl</code></dt><dd>Run the app’s tests.</dd></div>
          <div><dt><code>twila build android examples/counter.twl</code></dt><dd>Make an APK. On a Mac, <code>twila build ios</code> makes an .ipa.</dd></div>
        </dl>
        <p><a href="/docs/install">Other ways to install</a>, or go straight to the <a href="/docs/tutorial">tutorial</a>.</p>
      </section>

      <section class="shell section" aria-labelledby="code-title">
        <h2 id="code-title">Storage, tests and errors are in the language</h2>
        <div class="code-and-notes">
          <CodeWindow label="examples" :tabs="['todos.twl', 'todos test', 'checkout.twl']">
            <template #panel-0><slot name="todos" /></template>
            <template #panel-1><slot name="test" /></template>
            <template #panel-2><slot name="checkout" /></template>
          </CodeWindow>
          <dl class="notes">
            <div v-for="note in notes" :key="note[0]"><dt><a :href="note[2]"><code>{{ note[0] }}</code></a></dt><dd>{{ note[1] }}</dd></div>
          </dl>
        </div>
      </section>

      <section class="shell section two-columns" aria-labelledby="errors-title">
        <div>
          <h2 id="errors-title">Compiler errors include the fix</h2>
          <p>Each error points at the code, gives the reason and suggests a change. <code>twila fix</code> applies the safe ones, and the <a href="/docs/editor">VS Code and Zed extensions</a> show them as you type.</p>
          <p>Every code has a longer explanation in the <a href="/docs/error-index">error index</a>.</p>
        </div>
        <CodeWindow label="twila check"><slot name="error" /></CodeWindow>
      </section>

      <section class="shell section" aria-labelledby="apps-title">
        <h2 id="apps-title">Example apps</h2>
        <p>Each app has its source, tests and a guide in <a href="/examples">Examples</a>.</p>
        <ul class="apps">
          <li v-for="app in apps" :key="app.name">
            <img class="shot" :src="`/examples/${app.image}.webp`" :alt="app.alt" width="390" :height="app.height" loading="lazy">
            <h3><a :href="app.link">{{ app.name }}</a></h3>
            <p>{{ app.text }}</p>
          </li>
        </ul>
      </section>

      <section class="shell section" aria-labelledby="speed-title">
        <h2 id="speed-title">Measured against React Native and Flutter</h2>
        <p>The same three apps, built for release in each framework. Android 14 emulator on a Mac, 8 December 2026, medians of three rounds.</p>
        <div class="table-scroll" tabindex="0" role="region" aria-labelledby="speed-title">
          <table>
            <thead><tr><th scope="col">Measure</th><th scope="col">{{ settings.name }}</th><th scope="col">React Native</th><th scope="col">Flutter</th></tr></thead>
            <tbody><tr v-for="row in measured" :key="row[0]"><th scope="row">{{ row[0] }}</th><td v-for="value in row.slice(1)" :key="value">{{ value }}</td></tr></tbody>
          </table>
        </div>
        <p>{{ settings.name }} dropped the most frames here. On a Galaxy S24 it was level with React Native, with 0.22 % late frames or fewer, and showed content in 118 to 125 ms against 160 to 172 for the other two. The goals are 70 ms to content on a Pixel 8a, 90 ms on an iPhone and no blank rows while scrolling. Low-end phones haven’t been measured yet. <a href="/docs/performance">Method, raw data and more frameworks</a></p>
      </section>

      <section class="shell section" aria-labelledby="included-title">
        <h2 id="included-title">What’s included</h2>
        <dl class="included">
          <div v-for="area in settings.status.worksToday" :key="area.name"><dt><a :href="area.link">{{ area.name }}</a></dt><dd>{{ area.items }}</dd></div>
          <div><dt>Coming later</dt><dd>{{ settings.status.comingLater.join(', ') }}.</dd></div>
        </dl>
      </section>
    </main>
    <footer class="site-footer"><div class="shell">
      <Wordmark />
      <nav aria-label="Footer"><a href="/docs/">Docs</a><a href="/examples">Examples</a><a href="/blog">Blog</a><a href="/docs/contributing">Contributing</a><a href="/llms.txt">llms.txt</a><a :href="settings.githubUrl">GitHub</a></nav>
      <span>{{ settings.license }}</span>
    </div></footer>
  </div>
</template>
