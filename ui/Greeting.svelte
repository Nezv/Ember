<script lang="ts">
  // What an empty chat says over its message box: hello to the person this PC belongs to.
  import { baseName, ember } from "./store.svelte";
  let who = $derived(baseName(ember.home));
</script>

<h1>What's up next{who ? `, ${who}` : ""}?</h1>

<style>
  h1 {
    margin: 0 0 22px;
    font: 400 var(--f32)/1.2 var(--display);
    letter-spacing: -0.01em;
    text-align: center;
  }
</style>
