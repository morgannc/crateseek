<script lang="ts">
  import { onMount } from 'svelte';
  import { ping, translateError } from './lib/ipc';

  let status = $state('connecting');

  onMount(async () => {
    try {
      status = await ping();
    } catch (error) {
      status = translateError(error);
    }
  });
</script>

<main>
  <section class="card">
    <h1>Crateseek</h1>
    <p class="tagline">Music discovery on the Soulseek network</p>
    <p class="status" data-testid="status">ipc: {status}</p>
  </section>
</main>
