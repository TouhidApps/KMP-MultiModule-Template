package com.touhidapps.kmp.server

import kotlinx.serialization.Serializable
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.RestController

@Serializable
data class HealthResponse(val status: String)

/** Liveness check for load balancers and uptime monitors. */
@RestController
class HealthController {
    @GetMapping("/health")
    fun health(): HealthResponse = HealthResponse(status = "ok")
}
