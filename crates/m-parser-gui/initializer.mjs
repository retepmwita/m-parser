export default function initializer() {
  const percentLabel = document.getElementById("loading-percent");
  const text = document.getElementById("loading-text");
  const set = (element, value) => {
    if (element && element.textContent !== value) element.textContent = value;
  };

  return {
    onProgress: ({ current, total }) => {
      if (!total) return; // size unknown: spinner only
      const percent = Math.min(100, Math.floor((current / total) * 100));
      set(percentLabel, `${percent}%`);
      if (percent === 100) set(text, "Starting M-Parser…");
    },
    onFailure: (error) => {
      // Slint on the web throws this deliberately; it is not a failure.
      if (String(error?.message).startsWith("Using exceptions for control flow")) return;
      set(text, "M-Parser failed to load. See the browser console.");
      document.querySelector(".loader")?.remove();
    },
  };
}
