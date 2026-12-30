#include <jni.h>
#include <cactus_engine.h>
#include <cstring>
#include <string>
#include <vector>

namespace {
std::string bytes(JNIEnv* env, jbyteArray value) {
    if (!value) return {};
    const auto size = env->GetArrayLength(value);
    std::string out(size, '\0');
    if (size) env->GetByteArrayRegion(value, 0, size, reinterpret_cast<jbyte*>(out.data()));
    return out;
}

jbyteArray response(JNIEnv* env, const std::vector<char>& buffer) {
    const auto size = std::strlen(buffer.data());
    auto result = env->NewByteArray(static_cast<jsize>(size));
    if (result && size) env->SetByteArrayRegion(result, 0, static_cast<jsize>(size),
        reinterpret_cast<const jbyte*>(buffer.data()));
    return result;
}
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_needledive_android_CactusBridge_transcribeNative(
    JNIEnv* env, jobject, jbyteArray weights, jbyteArray audio) {
    const auto modelPath = bytes(env, weights);
    const auto audioPath = bytes(env, audio);
    auto model = cactus_init(modelPath.c_str(), nullptr, false);
    if (!model) return env->NewByteArray(0);
    std::vector<char> output(65536, 0);
    int result = cactus_transcribe(model, audioPath.c_str(), nullptr, output.data(),
        output.size(), nullptr, nullptr, nullptr, nullptr, 0);
    cactus_destroy(model);
    if (result < 0) return env->NewByteArray(0);
    output.back() = 0;
    return response(env, output);
}

extern "C" JNIEXPORT jbyteArray JNICALL
Java_com_needledive_android_CactusBridge_completeNative(
    JNIEnv* env, jobject, jbyteArray weights, jbyteArray messages, jbyteArray tools) {
    const auto modelPath = bytes(env, weights);
    const auto input = bytes(env, messages);
    const auto toolJson = bytes(env, tools);
    auto model = cactus_init(modelPath.c_str(), nullptr, false);
    if (!model) return env->NewByteArray(0);
    std::vector<char> output(65536, 0);
    int result = cactus_complete(model, input.c_str(), output.data(), output.size(),
        nullptr, toolJson.c_str(), nullptr, nullptr, nullptr, 0);
    cactus_destroy(model);
    if (result < 0) return env->NewByteArray(0);
    output.back() = 0;
    return response(env, output);
}
