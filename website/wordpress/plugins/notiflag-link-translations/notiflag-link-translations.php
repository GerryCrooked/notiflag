<?php
/**
 * Plugin Name: Notiflag link translations
 * Description: REST-Route, mit der der Website-Workflow deutsche und englische Seiten in Polylang verknüpft (das kann Polylang Free nicht über die REST-API).
 * Version: 1.0.0
 * Author: IT-Klein
 * License: AGPL-3.0-only
 * Requires PHP: 7.4
 *
 * POST /wp-json/notiflag/v1/link-translations {"de": <page id>, "en": <page id>}
 * Answers {"changed": true|false}. Only for users who may edit both pages.
 */
if (!defined('ABSPATH')) {
    exit;
}

add_action('rest_api_init', function () {
    $id = ['type' => 'integer', 'required' => true, 'minimum' => 1];
    register_rest_route('notiflag/v1', '/link-translations', [
        'methods' => 'POST',
        'args' => ['de' => $id, 'en' => $id],
        'permission_callback' => function (WP_REST_Request $request) {
            return current_user_can('edit_post', $request['de']) && current_user_can('edit_post', $request['en']);
        },
        'callback' => function (WP_REST_Request $request) {
            if (!function_exists('pll_save_post_translations')) {
                return new WP_Error('notiflag_no_polylang', 'Polylang is not active.', ['status' => 501]);
            }
            $pair = ['de' => $request['de'], 'en' => $request['en']];
            foreach ($pair as $lang => $post_id) {
                if (get_post_type($post_id) !== 'page' || pll_get_post_language($post_id) !== $lang) {
                    return new WP_Error('notiflag_wrong_page', "$post_id is not a page in the language $lang.", ['status' => 400]);
                }
            }
            $old = array_map('intval', pll_get_post_translations($pair['de']));
            if (($old['en'] ?? 0) === $pair['en']) {
                return ['changed' => false];
            }
            pll_save_post_translations(array_merge($old, $pair));
            return ['changed' => true];
        },
    ]);
});
