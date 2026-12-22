<script lang="ts">
  let { eyebrow, title, empty_title, empty_hint }: {
    eyebrow: string;
    title: string;
    empty_title: string;
    empty_hint: string;
  } = $props();
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{eyebrow}</p>
      <h1>{title}</h1>
    </div>
  </header>
  <div class="placeholder">
    <span class="tuner-mark" aria-hidden="true"></span>
    <strong>{empty_title}</strong>
    <p>{empty_hint}</p>
  </div>
</section>

<style>
  .placeholder {
    flex: 1;
    min-height: 12rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
    text-align: center;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--muted);
    padding: 2rem;
  }
  .placeholder strong { color: var(--text); font: 600 1.05rem/1.3 var(--font-display); }
  .placeholder p { margin: 0; max-width: 30rem; font-size: 0.86rem; }
  .tuner-mark {
    width: 2.5rem;
    height: 2.5rem;
    border-radius: 50%;
    border: 2px solid var(--accent);
    position: relative;
    margin-bottom: 0.4rem;
  }
  .tuner-mark::after {
    content: '';
    position: absolute;
    inset: 0.55rem;
    border-radius: 50%;
    background: var(--accent-2);
    opacity: 0.75;
  }
</style>
