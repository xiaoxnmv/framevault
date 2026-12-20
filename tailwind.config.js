/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        desk: {
          bg: "var(--desk-bg)",
          sidebar: "var(--desk-sidebar)",
          panel: "var(--desk-panel)",
          raised: "var(--desk-raised)",
          border: "var(--desk-border)",
          borderStrong: "var(--desk-border-strong)",
          text: "var(--desk-text)",
          muted: "var(--desk-muted)",
          dim: "var(--desk-dim)",
          accent: "var(--desk-accent)",
          accentHover: "var(--desk-accent-hover)",
          rec: "var(--desk-rec)",
          ok: "var(--desk-ok)",
          warn: "var(--desk-warn)",
        },
      },
      borderRadius: {
        desk: "var(--desk-radius)",
      },
      fontFamily: {
        sans: [
          "Segoe UI Variable",
          "Segoe UI",
          "Microsoft YaHei UI",
          "Microsoft YaHei",
          "system-ui",
          "sans-serif",
        ],
        mono: ["Cascadia Mono", "Consolas", "ui-monospace", "monospace"],
      },
    },
  },
  plugins: [],
};
