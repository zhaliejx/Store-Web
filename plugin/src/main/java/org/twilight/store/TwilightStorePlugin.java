package org.twilight.store;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import org.bukkit.Bukkit;
import org.bukkit.configuration.ConfigurationSection;
import org.bukkit.plugin.java.JavaPlugin;
import org.bukkit.scheduler.BukkitTask;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

public final class TwilightStorePlugin extends JavaPlugin {
    private HttpClient client;
    private BukkitTask pollTask;
    private final Set<String> processing = ConcurrentHashMap.newKeySet();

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

    private String apiBase() { return getConfig().getString("api-url", "").replaceAll("/+$", ""); }
    private String token() { return getConfig().getString("api-token", ""); }

    private void poll() {
        if (apiBase().isBlank() || token().isBlank()) return;
        try {
            HttpRequest request = HttpRequest.newBuilder()
                .uri(URI.create(apiBase() + "/api/plugin/claims"))
                .timeout(Duration.ofSeconds(12))
                .header("Authorization", "Bearer " + token())
                .GET().build();
            client.sendAsync(request, HttpResponse.BodyHandlers.ofString())
                .thenAccept(response -> {
                    if (response.statusCode() != 200) {
                        getLogger().warning("Store API returned HTTP " + response.statusCode());
                        return;
                    }
                    try {
                        JsonArray orders = JsonParser.parseString(response.body()).getAsJsonArray();
                        for (JsonElement element : orders) {
                            JsonObject order = element.getAsJsonObject();
                            String orderId = order.get("order_id").getAsString();
                            String player = order.get("player_name").getAsString();
                            if (!processing.add(orderId)) continue;
                            deliver(orderId, player, order.getAsJsonArray("items"));
                        }
                    } catch (Exception error) {
                        getLogger().warning("Invalid delivery response: " + error.getMessage());
                    }
                }).exceptionally(error -> {
                    getLogger().warning("Unable to reach Twilight Store API: " + error.getMessage());
                    return null;
                });
        } catch (Exception error) {
            getLogger().warning("Invalid Store API URL: " + error.getMessage());
        }
    }

    private void deliver(String orderId, String playerName, JsonArray items) {
        if (!orderId.matches("[a-f0-9-]{36}") || !playerName.matches("[A-Za-z0-9_]{3,16}")) {
            getLogger().warning("Order " + orderId + " has invalid delivery identity; it was not delivered.");
            processing.remove(orderId);
            return;
        }
        ConfigurationSection productCommands = getConfig().getConfigurationSection("delivery-products");
        if (productCommands == null) {
            getLogger().warning("No delivery-products configuration exists; order " + orderId + " was not delivered.");
            processing.remove(orderId);
            return;
        }

        java.util.List<String> commands = new java.util.ArrayList<>();
        try {
            for (JsonElement element : items) {
                JsonObject item = element.getAsJsonObject();
                String productId = item.get("product_id").getAsString();
                int quantity = Math.max(1, Math.min(50, item.get("quantity").getAsInt()));
                java.util.List<String> templates = productCommands.getStringList(productId);
                if (templates.isEmpty()) {
                    throw new IllegalStateException("No delivery commands configured for product " + productId);
                }
                for (String template : templates) {
                    String command = template.replace("{player}", playerName)
                        .replace("{product_id}", productId)
                        .replace("{quantity}", Integer.toString(quantity))
                        .replace("{order_id}", orderId);
                    if (command.isBlank() || command.startsWith("/") || command.indexOf(10) >= 0 || command.indexOf(13) >= 0) {
                        throw new IllegalArgumentException("Invalid command template for product " + productId);
                    }
                    commands.add(command);
                }
            }
            if (commands.isEmpty()) throw new IllegalStateException("Order contains no deliverable items");
        } catch (Exception error) {
            getLogger().severe("Order " + orderId + " was not delivered: " + error.getMessage());
            processing.remove(orderId);
            return;
        }

        Bukkit.getScheduler().runTask(this, () -> {
            try {
                for (String command : commands) Bukkit.dispatchCommand(Bukkit.getConsoleSender(), command);
                acknowledge(orderId);
            } catch (Exception error) {
                getLogger().severe("Delivery failed for order " + orderId + ": " + error.getMessage());
                processing.remove(orderId);
            }
        });
    }

    private void acknowledge(String orderId) {
        try {
            HttpRequest request = HttpRequest.newBuilder()
                .uri(URI.create(apiBase() + "/api/plugin/claims/" + orderId + "/ack"))
                .timeout(Duration.ofSeconds(12))
                .header("Authorization", "Bearer " + token())
                .POST(HttpRequest.BodyPublishers.ofString("{}", StandardCharsets.UTF_8)).build();
            client.sendAsync(request, HttpResponse.BodyHandlers.ofString())
                .thenAccept(response -> {
                    if (response.statusCode() >= 200 && response.statusCode() < 300) {
                        getLogger().info("Delivered and acknowledged store order " + orderId);
                    } else {
                        getLogger().warning("Could not acknowledge order " + orderId + " (HTTP " + response.statusCode() + ")");
                        processing.remove(orderId);
                    }
                }).exceptionally(error -> {
                    getLogger().warning("Acknowledgement failed for order " + orderId + ": " + error.getMessage());
                    processing.remove(orderId);
                    return null;
                });
        } catch (Exception error) {
            getLogger().warning("Could not acknowledge order " + orderId + ": " + error.getMessage());
            processing.remove(orderId);
        }
    }
}
