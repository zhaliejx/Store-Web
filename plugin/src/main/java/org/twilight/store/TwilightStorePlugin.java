package org.twilight.store;

import org.bukkit.Bukkit;
import org.bukkit.configuration.file.FileConfiguration;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.scheduler.BukkitTask;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.HashSet;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;

public final class TwilightStorePlugin extends JavaPlugin {
    private HttpClient client;
    private BukkitTask pollTask;
    private final Set<String> processedOrders = new HashSet<>();

    @Override public void onEnable() {
        saveDefaultConfig();
        client = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(8)).build();
        long interval = Math.max(10, getConfig().getLong("poll-interval-seconds", 20));
        pollTask = Bukkit.getScheduler().runTaskTimerAsynchronously(this, this::poll, 40L, interval * 20L);
        getLogger().info("Twilight Store connector enabled.");
    }

    @Override public void onDisable() {
        if (pollTask != null) pollTask.cancel();
    }

    private void poll() {
        FileConfiguration config = getConfig();
        String base = config.getString("api-url", "").replaceAll("/+$", "");
        String token = config.getString("api-token", "");
        if (base.isBlank() || token.isBlank()) return;
        try {
            HttpRequest request = HttpRequest.newBuilder()
                .uri(URI.create(base + "/api/plugin/claims"))
                .timeout(Duration.ofSeconds(12))
                .header("Authorization", "Bearer " + token)
                .GET().build();
            client.sendAsync(request, HttpResponse.BodyHandlers.ofString())
                .thenAccept(response -> {
                    if (response.statusCode() != 200) {
                        getLogger().warning("Store API returned HTTP " + response.statusCode());
                        return;
                    }
                    // Delivery payload parsing is intentionally delegated to a
                    // future verified order-claim protocol; never execute arbitrary
                    // commands from an untrusted API response.
                }).exceptionally(error -> {
                    getLogger().warning("Unable to reach Twilight Store API: " + error.getMessage());
                    return null;
                });
        } catch (Exception error) {
            getLogger().warning("Invalid Store API URL: " + error.getMessage());
        }
    }
}
