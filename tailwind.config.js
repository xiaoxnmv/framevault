/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        desk: {
          bg: "#0e0f11",
          sidebar: "#131417",
          panel: "#181a1f",
          raised: "#1f2228",
          border: "#2a2e36",
          borderStrong: "#383e49",
          text: "#e6e8ec",
          muted: "#949aa6",
          dim: "#686f7b",
          accent: "#3b82f6",
          accentHover: "#2563eb",
          rec: "#e5484d",
          ok: "#30a46c",
          warn: "#e5a000",
        },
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
