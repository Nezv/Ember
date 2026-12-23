<script lang="ts">
  // One kept picture, fetched by its name; says so when it is gone.
  import { pictureUrl, type Shot } from "./pictures";

  let { picture }: { picture: Shot } = $props();

  let url = $state("");
  let gone = $state(false);

  $effect(() => {
    const file = picture.file;
    url = "";
    gone = false;
    pictureUrl(file).then(
      (u) => file === picture.file && (url = u),
      () => file === picture.file && (gone = true),
    );
  });
</script>

{#if url}
  <img src={url} alt={picture.caption || picture.name || "picture"} />
{:else if gone}
  <span class="gone">The picture is gone</span>
{/if}

<style>
  img {
    display: block;
    max-width: 100%;
    max-height: 100%;
    margin: auto;
    object-fit: contain;
  }
  .gone {
    color: var(--muted);
    font-size: var(--f12);
  }
</style>
