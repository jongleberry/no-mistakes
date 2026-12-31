export default api => api.env("test") ? { plugins: ["./plugin"] } : { presets: ["./preset"] };
