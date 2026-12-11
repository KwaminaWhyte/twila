<script setup lang="ts">
import settings from '../../../site.config.json'
import CodeWindow from './CodeWindow.vue'
import InstallCommand from './InstallCommand.vue'
import Wordmark from './Wordmark.vue'
import WovenEmblem from './WovenEmblem.vue'

const principles = [
  ['Truly native.', 'Real platform views. Native machine code. Platform conventions respected.', 'native'],
  ['Fast on cheap phones.', 'Every feature has a performance budget set for a low-end Android phone.', 'phone'],
  ['Reliable by default.', 'No null, no data races, no unhandled errors, no updates to dead screens.', 'reliable'],
  ['Errors that teach.', 'What happened, why it happened, and exactly how to fix it.', 'errors']
]
const features = [
  ['Stored state', 'Saved on the device. Still there after a crash or a kill mid-write.'],
  ['Native lists', 'Real recycled views. No blank rows while scrolling.'],
  ['Bindings', 'Connect your controls to state, with a small $binding.'],
  ['Tests that tap', 'Built-in tests use your app the way a person would.']
]
const goals = [
  ['Time to content, Pixel 8a', '70 ms or less'],
  ['Time to content, iPhone', '90 ms or less'],
  ['Chat app size, Android / iPhone', '12 MB / 15 MB or less'],
  ['Memory after 60 s, Pixel', '110 MB or less'],
  ['Blank rows while scrolling', 'zero, always']
]
const today = settings.status.worksToday
const later = settings.status.comingLater
</script>

<template>
  <div class="landing"><main>
    <section class="hero section-shell" aria-labelledby="hero-title">
      <div class="hero-weave" aria-hidden="true"></div><div class="hero-orbits" aria-hidden="true"><span></span><span></span><span></span></div>
      <div class="hero-copy">
        <div class="hero-identity"><WovenEmblem /><span>{{ settings.name }}</span><i class="identity-spark spark-one" aria-hidden="true">✧</i><i class="identity-spark spark-two" aria-hidden="true">✳</i></div>
        <p class="hero-status"><span></span> {{ settings.status.label }}. In early development.</p>
        <h1 id="hero-title">Native apps,<br><span class="woven-word">woven in one language.</span><span class="headline-spark" aria-hidden="true">✧</span></h1>
        <p class="hero-subtitle">{{ settings.tagline }}<br>Beautiful to write. Kind when you make mistakes.<br class="subtitle-break"> Built to be fast on a cheap Android phone.</p>
        <div class="actions"><a class="button primary" href="/docs/introduction">Get started</a><a class="button secondary" :href="settings.githubUrl"><svg viewBox="0 0 24 24" aria-hidden="true"><path fill="currentColor" d="m12 2 3.1 6.3 6.9 1-5 4.9 1.2 6.9-6.2-3.3-6.2 3.3L7 14.2l-5-4.9 6.9-1z"/></svg>Star on GitHub</a></div>
        <InstallCommand />
      </div>
      <div class="hero-example">
        <div class="example-label"><span class="little-line"></span> A whole app. A few threads.</div>
        <CodeWindow label="counter.twl"><slot name="counter" /></CodeWindow>
        <p class="code-caption">Becomes a real TextView and Button on Android.<br>No JavaScript, no WebView.</p>
      </div>
      <a class="explore-cue" href="#start-title"><span>Discover the threads</span><span class="scroll-stitch" aria-hidden="true"></span></a><div class="hero-foot"><span>Ahead-of-time compiled</span><span>Real platform views</span><span>Made for everyday phones</span></div>
    </section>

    <div class="woven-divider" aria-hidden="true"></div>

    <section class="section-shell section-space reveal start-section" aria-labelledby="start-title">
      <div class="section-heading"><p class="eyebrow">Try it in a few minutes</p><h2 id="start-title">Build, run, test.<br>Three commands.</h2><p>Install the CLI, then run Counter in your browser. No Rust needed.</p></div>
      <ol class="three-grid start-steps">
        <li><article><span class="card-label">1. INSTALL</span><h3>Get the CLI.</h3><p>With Homebrew on macOS or Linux. <a href="/docs/install">Install</a> has the script and the other ways.</p><code>brew install kwaminawhyte/twila/twila</code></article></li>
        <li><article><span class="card-label">2. RUN</span><h3>See it live.</h3><p>In a clone of the repository, which has the examples. Open the printed URL. Edit the file and save: the preview reloads and keeps its state.</p><code>twila dev --web examples/counter.twl</code></article></li>
        <li><article><span class="card-label">3. TEST</span><h3>Check it works.</h3><p>Run the app's tests headless. Add <code>--android</code> or <code>--ios</code> to run them on a phone.</p><code>twila test examples/counter.twl</code></article></li>
      </ol>
      <p class="section-aside">Next: <a href="/docs/quick-start">Install and run</a> in detail, then build a market list in the <a href="/docs/tutorial">tutorial</a>.</p>
    </section>

    <div class="woven-divider narrow" aria-hidden="true"></div>

    <section class="section-shell section-space reveal" aria-labelledby="principles-title">
      <div class="section-heading"><p class="eyebrow">The threads we build on</p><h2 id="principles-title">Good foundations.<br>In this order.</h2><p>Four principles guide every decision.</p></div>
      <ol class="principles-grid">
        <li v-for="(principle, index) in principles" :key="principle[0]" class="principle-card">
          <span class="principle-rank">0{{ index + 1 }}</span>
          <svg class="principle-icon" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <template v-if="index === 0"><rect x="7" y="5" width="26" height="30" rx="4"/><path d="M7 13h26M16 29h8M16 19h8"/></template>
            <template v-else-if="index === 1"><path d="m24 4-14 19h11l-5 13 15-20H20z"/></template>
            <template v-else-if="index === 2"><path d="m20 4 13 6v10c0 8-13 16-13 16S7 28 7 20V10zM13 20l5 5 10-11"/></template>
            <template v-else><path d="M7 8h26v20H18l-9 7V28H7zM14 15h12M14 21h8"/></template>
          </svg>
          <h3>{{ principle[0] }}</h3><p>{{ principle[1] }}</p>
        </li>
      </ol>
    </section>

    <section class="tinted-section native-section"><div class="section-shell section-space reveal">
      <div class="split-heading"><div><p class="eyebrow">Small language. Real apps.</p><h2>Write it once,<br>it's native.</h2></div><p>A to-do list with memory, a native list and a test. The pieces belong together.</p></div>
      <div class="demo-grid"><CodeWindow label="todos" :tabs="['todos.twl', 'test']"><template #panel-0><slot name="todos" /></template><template #panel-1><slot name="test" /></template></CodeWindow>
        <div class="feature-stack"><article v-for="(feature, index) in features" :key="feature[0]"><span class="feature-glyph" aria-hidden="true">{{ ['▤', '☷', '$', '✓'][index] }}</span><div><h3>{{ feature[0] }}</h3><p>{{ feature[1] }}</p></div></article><a class="text-link" href="/examples/todos">Explore the full example</a></div>
      </div>
      <p class="section-aside">Compile-time reactivity updates only the views that read a value. <a href="/docs/reactivity">See how reactivity works</a></p>
    </div></section>

    <section class="section-shell section-space reveal split-section errors-section">
      <div class="section-heading"><p class="eyebrow">A compiler on your side</p><h2>Errors that<br><span class="green-text">teach.</span></h2><p>Every error says what happened, why, and how to fix it, with a fix the editor can apply.</p><p class="muted-note">The same errors and fixes show in your editor as you type, through <a href="/docs/editor">twila lsp and the VS Code extension</a>.</p><a class="text-link" href="/docs/e0204">Read about E0204</a></div>
      <CodeWindow label="terminal"><slot name="error" /></CodeWindow>
    </section>

    <div class="woven-divider narrow" aria-hidden="true"></div>

    <section class="section-shell section-space reveal failures-section">
      <div class="split-heading"><div><p class="eyebrow">Make room for the unexpected</p><h2>Failures you<br>can't forget.</h2></div><p>A payment can fail. Your types say so. Your screen knows what to show next.</p></div>
      <div class="demo-grid checkout-grid"><CodeWindow label="checkout.twl"><slot name="checkout" /></CodeWindow><div class="notes-stack"><article><code>! HttpError</code><h3>A failure has a type.</h3><p>The function tells you it can fail. The compiler makes sure you handle it.</p></article><article><code>catch</code><h3>Handle the hard part.</h3><p>Give the failure a place in your app, with a message and a way to try again.</p></article><article><code>match</code><h3>Every state, covered.</h3><p>Idle, paying, paid or failed. An exhaustive match connects each state to its UI.</p></article><p class="muted-note">Sample endpoint only. No payment provider is connected.</p></div></div>
    </section>

    <section class="agents-section"><div class="section-shell section-space reveal">
      <div class="section-heading"><p class="eyebrow">For your next pair programmer</p><h2>Built for AI agents.<br>Helpful for humans, too.</h2><p>A language that is easy to get right, with tools to check the work.</p></div>
      <div class="three-grid"><article><span class="card-label">CONTEXT</span><h3>A spec that fits.</h3><p>A short language reference fits in a model's context. Start with the site's <a href="/llms.txt">llms.txt</a>.</p></article><article><span class="card-label">FEEDBACK</span><h3>Errors tools can read.</h3><p>Machine-readable diagnostics give an agent useful feedback after each edit.</p><code>twila check --json</code></article><article><span class="card-label">INTERACTION</span><h3>See it. Use it. Check it.</h3><p>Let an agent see and use the running app, the way a person would.</p><code>twila drive</code></article></div>
      <p class="section-aside"><code>twila mcp</code> gives an agent 52 tools. <a href="/docs/mcp">Set it up</a></p>
    </div></section>

    <section class="section-shell section-space reveal split-section goals-section">
      <div class="section-heading"><p class="eyebrow">Every megabyte matters</p><h2>Built for<br>cheap phones.</h2><p>For most of the world's phones: little RAM, patchy networks, data that costs real money. For the phones people have, and the data they pay for.</p><p>These are <strong>goals</strong> for a low-end phone. The first results, from emulators and a Galaxy S24, are on the <a href="/docs/performance">performance page</a> with methods and raw data. The low-end phone comes next.</p><span class="pill goal-pill">Goals, not measured results</span></div>
      <div class="goals-table"><table><caption>Performance goals</caption><thead><tr><th scope="col">Metric</th><th scope="col">Goal</th></tr></thead><tbody><tr v-for="goal in goals" :key="goal[0]"><th scope="row">{{ goal[0] }}</th><td>{{ goal[1] }}</td></tr></tbody></table></div>
    </section>

    <section class="tinted-section"><div class="section-shell section-space reveal">
      <div class="split-heading"><div><p class="eyebrow">Out in the open</p><h2>A work in progress.<br>Here's where we are.</h2></div><p>{{ settings.status.summary }} A small language being built with care.</p></div>
      <div class="status-grid"><article class="today"><div class="status-heading"><h3>Works today</h3><span class="pill available">{{ settings.status.label }}</span></div><ul><li v-for="item in today" :key="item"><span aria-hidden="true">✓</span>{{ item }}</li></ul><a class="text-link" href="/docs/cli">Explore available commands</a></article><article class="later"><div class="status-heading"><h3>Coming later</h3><span class="pill">Planned</span></div><ul><li v-for="item in later" :key="item"><span aria-hidden="true">○</span>{{ item }}</li></ul></article></div>
    </div></section>

    <section class="section-shell closing reveal"><span class="tiny-weave" aria-hidden="true"></span><p class="eyebrow">Pick up a thread</p><h2>Your next app<br>starts with a little code.</h2><div class="actions"><a class="button primary" href="/docs/tutorial">Start the tutorial</a><a class="button secondary" :href="settings.githubUrl">Star on GitHub</a></div><p>The name comes from twill, a woven fabric: apps and games, woven from the same threads.</p></section>
    </main><footer class="site-footer"><div class="section-shell"><div class="footer-main"><Wordmark /><p>Built for the phones people actually use.</p><nav aria-label="Footer"><a href="/docs/">Docs</a><a href="/docs/tutorial">Tutorial</a><a href="/examples">Examples</a><a href="/docs/contributing">Contributing</a><a :href="settings.githubUrl">GitHub</a></nav></div><div class="footer-bottom"><span>{{ settings.tagline }}</span><span>{{ settings.license }}</span></div></div></footer>
  </div>
</template>
