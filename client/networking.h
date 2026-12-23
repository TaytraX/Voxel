#include <array>
#include <glm/glm.hpp>
#include "engine_constants.hpp"
#include "ankerl/unordered_dense.h"
#define GLM_ENABLE_EXPERIMENTAL
#include <glm/gtx/hash.hpp>
#include "mesher.h"
#include <vector>


enum Event {
	Snapshot = 0,
	BlockBreak = 3,
	BlockPlace = 4,
	None
};

void pushChunkUpdate(const glm::ivec3 chunkPos);
std::vector<glm::ivec3> drainChunkUpdates();

void connectToServer(const char* serverIp, int serverPort);
void recvPacket(ankerl::unordered_dense::segmented_map<glm::ivec3, std::array<uint32_t, CHUNK_AXIS3_SIZE>>& scene, ankerl::unordered_dense::segmented_map<uint64_t, glm::vec3*>& entities);
void sendVelocity(const glm::vec3& velocity);
void closeConnection();
void block_Change(const glm::vec3& forward, uint8_t prot);

void integrateToServer(ankerl::unordered_dense::segmented_map<glm::ivec3, std::array<uint32_t, CHUNK_AXIS3_SIZE>>& scene, ankerl::unordered_dense::segmented_map<uint64_t, glm::vec3*>& entities);