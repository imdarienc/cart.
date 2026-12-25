/* A flat layer over rc_client, so that Rust never needs the layout of rcheevos' structs. */
#include "rc_api_runtime.h"
#include "rc_api_user.h"
#include "rc_client.h"
#include "rc_consoles.h"
#include "rc_hash.h"
#include "src/libretro/rc_libretro.h"

#include <stdlib.h>
#include <string.h>

/* The site adds this one to every game played on an emulator it has not approved. */
#define WARNING_ID 101000001u

typedef void (*cv_request_fn)(void* user, const char* url, const char* post, const char* content_type,
                              void* callback, void* callback_data);
typedef void (*cv_loaded_fn)(void* user, int result, const char* message);
typedef void (*cv_unlocked_fn)(void* user, uint32_t id);
typedef void (*cv_achievement_fn)(void* user, uint32_t id, const char* title, const char* description,
                                  const char* badge, uint32_t points, int unlocked, int64_t when, int type);
typedef void (*cv_text_fn)(void* user, const char* text);

typedef struct cv_t {
  rc_client_t* client;
  void* user;
  cv_request_fn on_request;
  cv_loaded_fn on_loaded;
  cv_unlocked_fn on_unlocked;
  rc_libretro_memory_regions_t regions;
  uint8_t* memory[4];
  size_t memory_size[4];
} cv_t;

static __thread const cv_t* mapping;

static uint32_t read_memory(uint32_t address, uint8_t* buffer, uint32_t num_bytes, rc_client_t* client) {
  const cv_t* cv = (const cv_t*)rc_client_get_userdata(client);
  return rc_libretro_memory_read(&cv->regions, address, buffer, num_bytes);
}

static void server_call(const rc_api_request_t* request, rc_client_server_callback_t callback,
                        void* callback_data, rc_client_t* client) {
  cv_t* cv = (cv_t*)rc_client_get_userdata(client);
  cv->on_request(cv->user, request->url, request->post_data, request->content_type,
                 (void*)callback, callback_data);
}

static void on_event(const rc_client_event_t* event, rc_client_t* client) {
  cv_t* cv = (cv_t*)rc_client_get_userdata(client);
  if (event->type == RC_CLIENT_EVENT_ACHIEVEMENT_TRIGGERED && event->achievement->id < WARNING_ID)
    cv->on_unlocked(cv->user, event->achievement->id);
}

static void on_login(int result, const char* message, rc_client_t* client, void* userdata) {
  cv_t* cv = (cv_t*)rc_client_get_userdata(client);
  (void)userdata;
  if (result != RC_OK)
    cv->on_loaded(cv->user, result, message);
}

static void on_load(int result, const char* message, rc_client_t* client, void* userdata) {
  cv_t* cv = (cv_t*)rc_client_get_userdata(client);
  (void)userdata;
  cv->on_loaded(cv->user, result, message);
}

static void core_memory(uint32_t id, rc_libretro_core_memory_info_t* info) {
  info->data = id < 4 ? mapping->memory[id] : NULL;
  info->size = id < 4 ? mapping->memory_size[id] : 0;
}

cv_t* cv_new(void* user, const char* host, cv_request_fn on_request, cv_loaded_fn on_loaded,
             cv_unlocked_fn on_unlocked) {
  cv_t* cv = (cv_t*)calloc(1, sizeof(cv_t));
  if (!cv)
    return NULL;
  cv->user = user;
  cv->on_request = on_request;
  cv->on_loaded = on_loaded;
  cv->on_unlocked = on_unlocked;
  cv->client = rc_client_create(read_memory, server_call);
  if (!cv->client) {
    free(cv);
    return NULL;
  }
  rc_client_set_userdata(cv->client, cv);
  rc_client_set_event_handler(cv->client, on_event);
  /* Rewind, save states and fast-forward are all here, and the site only approves emulators for
   * hardcore that turn them off. */
  rc_client_set_hardcore_enabled(cv->client, 0);
  if (host)
    rc_client_set_host(cv->client, host);
  return cv;
}

void cv_free(cv_t* cv) {
  rc_client_destroy(cv->client);
  rc_libretro_memory_destroy(&cv->regions);
  free(cv);
}

/* The core's memory, as the addresses the achievements are written in. Returns how much was found. */
size_t cv_map(cv_t* cv, uint32_t console, const struct retro_memory_descriptor* descriptors, unsigned count,
              uint8_t* const memory[4], const size_t memory_size[4]) {
  struct retro_memory_map map;
  size_t found = 0;
  uint32_t i;
  memset(&map, 0, sizeof(map));
  map.descriptors = descriptors;
  map.num_descriptors = count;
  memcpy(cv->memory, memory, sizeof(cv->memory));
  memcpy(cv->memory_size, memory_size, sizeof(cv->memory_size));
  rc_libretro_memory_destroy(&cv->regions);
  mapping = cv;
  rc_libretro_memory_init(&cv->regions, count ? &map : NULL, core_memory, console);
  mapping = NULL;
  for (i = 0; i < cv->regions.count; i++)
    if (cv->regions.data[i])
      found += cv->regions.size[i];
  return found;
}

uint32_t cv_read(const cv_t* cv, uint32_t address, uint8_t* buffer, uint32_t size) {
  return rc_libretro_memory_read(&cv->regions, address, buffer, size);
}

/* The name the site knows a game by. hash holds 33 bytes. */
int cv_hash(char* hash, uint32_t console, const uint8_t* rom, size_t size) {
  return rc_hash_generate_from_buffer(hash, console, rom, size);
}

void cv_load(cv_t* cv, const char* user, const char* token, const char* hash) {
  if (!rc_client_get_user_info(cv->client))
    rc_client_begin_login_with_token(cv->client, user, token, on_login, NULL);
  rc_client_begin_load_game(cv->client, hash, on_load, NULL);
}

void cv_respond(void* callback, void* callback_data, int status, const char* body, size_t size) {
  rc_api_server_response_t response;
  memset(&response, 0, sizeof(response));
  response.body = body;
  response.body_length = size;
  response.http_status_code = status;
  ((rc_client_server_callback_t)callback)(&response, callback_data);
}

void cv_frame(cv_t* cv) {
  rc_client_do_frame(cv->client);
}

void cv_idle(cv_t* cv) {
  rc_client_idle(cv->client);
}

void cv_reset(cv_t* cv) {
  rc_client_reset(cv->client);
}

/* The game jumped to another moment, so counts made on the way to this one no longer hold. */
void cv_jumped(cv_t* cv) {
  rc_client_deserialize_progress_sized(cv->client, NULL, 0);
}

int cv_loaded(const cv_t* cv) {
  return rc_client_is_game_loaded(cv->client);
}

uint32_t cv_game(const cv_t* cv, void* user, cv_text_fn title) {
  const rc_client_game_t* game = rc_client_get_game_info(cv->client);
  if (!game)
    return 0;
  title(user, game->title);
  return game->id;
}

int cv_beaten(const cv_t* cv) {
  rc_client_user_game_summary_t summary;
  rc_client_get_user_game_summary(cv->client, &summary);
  return summary.beaten_time != 0 || summary.completed_time != 0;
}

void cv_each(cv_t* cv, void* user, cv_achievement_fn each) {
  rc_client_achievement_list_t* list = rc_client_create_achievement_list(
      cv->client, RC_CLIENT_ACHIEVEMENT_CATEGORY_PROMOTED, RC_CLIENT_ACHIEVEMENT_LIST_GROUPING_LOCK_STATE);
  uint32_t i, j;
  if (!list)
    return;
  for (i = 0; i < list->num_buckets; i++) {
    for (j = 0; j < list->buckets[i].num_achievements; j++) {
      const rc_client_achievement_t* a = list->buckets[i].achievements[j];
      if (a->id < WARNING_ID)
        each(user, a->id, a->title, a->description, a->badge_name, a->points,
             a->unlocked != RC_CLIENT_ACHIEVEMENT_UNLOCKED_NONE, (int64_t)a->unlock_time, a->type);
    }
  }
  rc_client_destroy_achievement_list(list);
}

int cv_login_request(const char* user, const char* password, void* out, cv_text_fn post) {
  rc_api_login_request_t login;
  rc_api_request_t request;
  int result;
  memset(&login, 0, sizeof(login));
  login.username = user;
  login.password = password;
  result = rc_api_init_login_request(&request, &login);
  if (result == RC_OK)
    post(out, request.post_data);
  rc_api_destroy_request(&request);
  return result;
}

int cv_award_request(const char* user, const char* token, uint32_t id, const char* hash, uint32_t seconds,
                     void* out, cv_text_fn post) {
  rc_api_award_achievement_request_t award;
  rc_api_request_t request;
  int result;
  memset(&award, 0, sizeof(award));
  award.username = user;
  award.api_token = token;
  award.achievement_id = id;
  award.game_hash = hash;
  award.seconds_since_unlock = seconds;
  result = rc_api_init_award_achievement_request(&request, &award);
  if (result == RC_OK)
    post(out, request.post_data);
  rc_api_destroy_request(&request);
  return result;
}
